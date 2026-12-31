// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The two files of the robot arm, put together by hand, without the writer of the kernel.

use crate::Look;
use echoes_kernel::{Error, Result, Vec2, Vec3};
use std::f64::consts::TAU;

/// The height of the shoulder, then the lengths of the upper arm, the forearm and the hand, in millimetres.
pub(super) const LINKS: [f64; 4] = [330.0, 420.0, 360.0, 150.0];
/// Colours of the file, and how they look here.
pub(super) const COLOURS: [(&str, [f64; 3], Look); 3] = [
    ("paint", [0.9, 0.45, 0.05], Look::Yellow),
    ("cast iron", [0.03, 0.03, 0.03], Look::Black),
    ("steel", [0.55, 0.56, 0.57], Look::Steel),
];

/// How high the turning column is; the cheeks that hold the arm stand on it.
const COLUMN: f64 = 230.0;

/// A closed body between two outlines in level planes, each with a height.
struct Solid {
    points: Vec<Vec3>,
    triangles: Vec<[usize; 3]>,
}

/// Outlines with the same number of corners above each other, counter-clockwise from above; each of them is hollow
/// nowhere, so a fan closes the ends.
fn solid(rings: &[(Vec<Vec2>, f64)]) -> Solid {
    let n = rings[0].0.len();
    let points = rings.iter().flat_map(|(ring, z)| ring.iter().map(|p| Vec3::new(p.x, p.y, *z))).collect();
    let mut triangles = Vec::new();
    for k in 0..(rings.len() - 1) * n {
        let next = if k % n + 1 == n { k + 1 - n } else { k + 1 };
        triangles.extend([[k, next, next + n], [k, next + n, k + n]]);
    }
    let top = (rings.len() - 1) * n;
    for i in 1..n - 1 {
        triangles.extend([[0, i + 1, i], [top, top + i, top + i + 1]]);
    }
    Solid { points, triangles }
}

fn circle(radius: f64) -> Vec<Vec2> {
    (0..48).map(|i| TAU * f64::from(i) / 48.0).map(|t| Vec2::new(t.cos(), t.sin()) * radius).collect()
}

/// A link seen from the side: half a circle around each of its joints, the second one above the first.
fn link(first: f64, second: f64, long: f64) -> Vec<Vec2> {
    let half = |radius: f64, from: f64, middle: Vec2| {
        (0..=24)
            .map(move |i| from + TAU * f64::from(i) / 48.0)
            .map(move |t| middle + Vec2::new(t.cos(), t.sin()) * radius)
    };
    half(second, 0.0, Vec2::new(0.0, long)).chain(half(first, TAU / 2.0, Vec2::ZERO)).collect()
}

/// A link that is thinner at both of its flat sides than in its middle.
fn thick(first: f64, second: f64, long: f64, half: f64) -> Solid {
    let (small, large) = (link(first - 10.0, second - 10.0, long), link(first, second, long));
    solid(&[(small.clone(), -half), (large.clone(), 10.0 - half), (large, half - 10.0), (small, half)])
}

/// A drum with bevelled ends.
fn drum(radius: f64, from: f64, to: f64) -> Solid {
    let (small, large) = (circle(radius - 6.0), circle(radius));
    solid(&[(small.clone(), from), (large.clone(), from + 6.0), (large, to - 6.0), (small, to)])
}

/// One of the two cheeks beside the shoulder, 26 mm thick, from the column up to around the joint.
fn cheek() -> Solid {
    let mut outline = vec![Vec2::new(-84.0, 0.0), Vec2::new(84.0, 0.0)];
    let turns = (0..=24).map(|i| TAU * f64::from(i) / 48.0);
    outline.extend(turns.map(|t| Vec2::new(64.0 * t.cos(), LINKS[0] - COLUMN + 64.0 * t.sin())));
    solid(&[(outline.clone(), 58.0), (outline, 84.0)])
}

fn finger() -> Solid {
    let bar = |x0: f64, x1: f64, y: f64| {
        vec![Vec2::new(x0, y), Vec2::new(x1, y), Vec2::new(x1, y + 1.0), Vec2::new(x0, y + 1.0)]
    };
    let mut outline = bar(-11.0, 11.0, 0.0);
    outline[2].y = 80.0;
    outline[3].y = 80.0;
    let mut low = outline.clone();
    low[2] = Vec2::new(4.0, 80.0);
    low[3] = Vec2::new(-4.0, 80.0);
    solid(&[(low.clone(), -12.0), (outline, 0.0), (low, 12.0)])
}

/// A turn about the z axis of a node as four numbers. In the file the arm lies in the plane of x and y, with y up.
fn turned(angle: f64) -> String {
    format!("[0,0,{},{}]", (-angle / 2.0).sin(), (angle / 2.0).cos())
}

/// The text of the file, and the numbers that belong to it.
pub(super) fn write(base: f64, [shoulder, elbow, wrist]: [f64; 3]) -> Result<(String, Vec<u8>)> {
    let [_, upper, fore, hand] = LINKS;
    let bodies = [
        (
            "foot",
            1,
            solid(&[(circle(190.0), 0.0), (circle(190.0), 25.0), (circle(135.0), 45.0), (circle(120.0), 120.0)]),
        ),
        ("column", 0, solid(&[(circle(125.0), 120.0), (circle(125.0), COLUMN - 6.0), (circle(119.0), COLUMN)])),
        ("upper arm", 0, thick(88.0, 68.0, upper, 58.0)),
        ("forearm", 0, thick(64.0, 46.0, fore, 40.0)),
        ("hand", 2, thick(42.0, 26.0, hand - 62.0, 26.0)),
        ("large joint", 1, drum(46.0, 84.0, 100.0)),
        ("small joint", 1, drum(44.0, 40.0, 60.0)),
        ("finger", 1, finger()),
        ("cheek", 0, cheek()),
    ];
    let mut numbers: Vec<u8> = Vec::new();
    let (mut views, mut accessors, mut meshes) = (Vec::new(), Vec::new(), Vec::new());
    for (k, (name, colour, body)) in bodies.iter().enumerate() {
        let metres: Vec<[f32; 3]> = body.points.iter().map(|p| [p.x, p.y, p.z].map(|v| (v / 1000.0) as f32)).collect();
        let first = numbers.len();
        numbers.extend(metres.iter().flatten().flat_map(|v| v.to_le_bytes()));
        let second = numbers.len();
        for corner in body.triangles.iter().flatten() {
            let corner = u16::try_from(*corner).map_err(|_| Error::argument("too many corners"))?;
            numbers.extend(corner.to_le_bytes());
        }
        let end = |low: bool, i: usize| {
            let all = metres.iter().map(|p| p[i]);
            if low { all.fold(f32::MAX, f32::min) } else { all.fold(f32::MIN, f32::max) }
        };
        views.push(format!("{{\"buffer\":0,\"byteOffset\":{first},\"byteLength\":{}}}", second - first));
        views.push(format!("{{\"buffer\":0,\"byteOffset\":{second},\"byteLength\":{}}}", numbers.len() - second));
        accessors.push(format!(
            "{{\"bufferView\":{},\"componentType\":5126,\"count\":{},\"type\":\"VEC3\",\"min\":[{},{},{}],\"max\":[{},{},{}]}}",
            2 * k, metres.len(), end(true, 0), end(true, 1), end(true, 2), end(false, 0), end(false, 1), end(false, 2)
        ));
        let corners = 3 * body.triangles.len();
        accessors.push(format!(
            "{{\"bufferView\":{},\"componentType\":5123,\"count\":{corners},\"type\":\"SCALAR\"}}",
            2 * k + 1
        ));
        meshes.push(format!(
            "{{\"name\":\"{name}\",\"primitives\":[{{\"attributes\":{{\"POSITION\":{}}},\"indices\":{},\"material\":{colour}}}]}}",
            2 * k, 2 * k + 1
        ));
        // Every number of four bytes begins at a multiple of four
        numbers.resize(numbers.len().next_multiple_of(4), 0);
    }
    let materials = COLOURS.map(|(name, [r, g, b], _)| {
        format!("{{\"name\":\"{name}\",\"pbrMetallicRoughness\":{{\"baseColorFactor\":[{r},{g},{b},1],\"metallicFactor\":0.2}}}}")
    });
    // Up along a link, and to its side: the forearm lies beside the upper arm, the hand beside the forearm
    let at = |up: f64, aside: f64| format!("[0,{},{}]", up / 1000.0, aside / 1000.0);
    let (turn, half) = (base / 2.0, 0.5f64.sqrt());
    let nodes = [
        // The arm faces x where its base has not turned
        "{\"name\":\"robot\",\"children\":[1,2]}".to_string(),
        format!("{{\"name\":\"Foot\",\"mesh\":0,\"rotation\":[{},0,0,{half}]}}", -half),
        format!("{{\"name\":\"turntable\",\"rotation\":[0,{},0,{}],\"children\":[3,4,13,14]}}", turn.sin(), turn.cos()),
        format!("{{\"name\":\"Column\",\"mesh\":1,\"rotation\":[{},0,0,{half}]}}", -half),
        format!(
            "{{\"name\":\"Upper arm\",\"mesh\":2,\"translation\":{},\"rotation\":{},\"children\":[5,6,7,8]}}",
            at(LINKS[0], 0.0),
            turned(shoulder)
        ),
        "{\"name\":\"Shoulder, front\",\"mesh\":5}".to_string(),
        "{\"name\":\"Shoulder, back\",\"mesh\":5,\"rotation\":[0,1,0,0]}".to_string(),
        format!(
            "{{\"name\":\"Forearm\",\"mesh\":3,\"translation\":{},\"rotation\":{},\"children\":[9,10]}}",
            at(upper, -98.0),
            turned(elbow)
        ),
        format!("{{\"name\":\"Elbow, front\",\"mesh\":6,\"translation\":{}}}", at(upper, 18.0)),
        "{\"name\":\"Elbow, back\",\"mesh\":6,\"rotation\":[0,1,0,0]}".to_string(),
        format!(
            "{{\"name\":\"Hand\",\"mesh\":4,\"translation\":{},\"rotation\":{},\"children\":[11,12]}}",
            at(fore, 66.0),
            turned(wrist)
        ),
        "{\"name\":\"Finger, front\",\"mesh\":7,\"translation\":[0,0.07,0.039]}".to_string(),
        "{\"name\":\"Finger, back\",\"mesh\":7,\"translation\":[0,0.07,-0.039]}".to_string(),
        format!("{{\"name\":\"Cheek, front\",\"mesh\":8,\"translation\":{}}}", at(COLUMN, 0.0)),
        format!("{{\"name\":\"Cheek, back\",\"mesh\":8,\"translation\":{},\"rotation\":[0,1,0,0]}}", at(COLUMN, 0.0)),
    ];
    let text = format!(
        "{{\"asset\":{{\"version\":\"2.0\"}},\"scene\":0,\"scenes\":[{{\"nodes\":[0]}}],\n\"nodes\":[{}],\n\"meshes\":[{}],\n\
         \"materials\":[{}],\n\"accessors\":[{}],\n\"bufferViews\":[{}],\n\
         \"buffers\":[{{\"uri\":\"robot%20arm.bin\",\"byteLength\":{}}}]}}",
        nodes.join(",\n"),
        meshes.join(","),
        materials.join(","),
        accessors.join(","),
        views.join(","),
        numbers.len()
    );
    Ok((text, numbers))
}
