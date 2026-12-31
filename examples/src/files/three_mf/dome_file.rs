// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The 3MF file of the climbing dome, put together as text the way a small script does it, without the writer of the kernel.

use super::climbing_dome::COLOURS;
use echoes_kernel::{Result, Vec3, file::zip};
use std::collections::BTreeSet;
use std::f64::consts::TAU;

/// Knots of an icosahedron with one tip up, its sides cut into steps and its knots moved out to the ball; what lies
/// below the ground is left out. The triangles come with their corners counter-clockwise from outside.
fn dome(steps: u32, radius: f64) -> (Vec<Vec3>, Vec<[usize; 3]>) {
    let ring = |z: f64, phase: f64| {
        (0..5).map(move |i| {
            let turn = TAU * (f64::from(i) + phase) / 5.0;
            Vec3::new(turn.cos() * (1.0 - z * z).sqrt(), turn.sin() * (1.0 - z * z).sqrt(), z)
        })
    };
    let height = 1.0 / 5f64.sqrt();
    let (top, low): (Vec<Vec3>, Vec<Vec3>) = (ring(height, 0.0).collect(), ring(-height, 0.5).collect());
    let mut sides = Vec::new();
    for i in 0..5 {
        let next = (i + 1) % 5;
        sides.extend([[Vec3::Z, top[i], top[next]], [top[i], low[i], top[next]], [low[i], low[next], top[next]]]);
    }
    let mut knots: Vec<Vec3> = Vec::new();
    let mut faces = Vec::new();
    for [a, b, c] in sides {
        let mut knot = |i: u32, j: u32| {
            let way = (b - a) * f64::from(i) + (c - a) * f64::from(j) + a * f64::from(steps);
            let place = way * (radius / way.length());
            knots.iter().position(|k| (*k - place).length() < 1e-6 * radius).unwrap_or_else(|| {
                knots.push(place);
                knots.len() - 1
            })
        };
        for i in 0..steps {
            for j in 0..steps - i {
                faces.push([knot(i, j), knot(i + 1, j), knot(i, j + 1)]);
                if i + j + 1 < steps {
                    faces.push([knot(i + 1, j), knot(i + 1, j + 1), knot(i, j + 1)]);
                }
            }
        }
    }
    let ground = -0.3 * radius;
    faces.retain(|face| face.iter().all(|&k| knots[k].z > ground));
    (knots, faces)
}

fn vertices(points: &[Vec3]) -> String {
    let one = |p: &Vec3| format!("<vertex x=\"{:.4}\" y=\"{:.4}\" z=\"{:.4}\"/>", p.x, p.y, p.z);
    points.iter().map(one).collect()
}

/// A closed body between two outlines above each other, as the triangles of an object.
fn slab(id: u32, name: &str, colour: usize, low: &[Vec3], high: &[Vec3]) -> String {
    let n = low.len();
    let mut triangles = String::new();
    let mut add = |[a, b, c]: [usize; 3]| triangles += &format!("<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>");
    for i in 0..n {
        let j = (i + 1) % n;
        add([i, j, n + j]);
        add([i, n + j, n + i]);
        if i > 0 && j > 0 {
            add([0, j, i]);
            add([n, n + i, n + j]);
        }
    }
    let points = vertices(&[low, high].concat());
    format!(
        "<object id=\"{id}\" name=\"{name}\" pid=\"1\" pindex=\"{colour}\"><mesh><vertices>{points}</vertices>\
         <triangles>{triangles}</triangles></mesh></object>\n"
    )
}

/// The file: the dome as a lattice, some of its triangles as panels, and a foot that is used many times.
pub(super) fn write(steps: u32, radius: f64, bar: f64, panels: bool) -> Result<Vec<u8>> {
    let (knots, faces) = dome(steps, radius);
    let sides = faces.iter().flat_map(|f| [[f[0], f[1]], [f[1], f[2]], [f[2], f[0]]]);
    let beams: BTreeSet<[usize; 2]> = sides.map(|[a, b]| [a.min(b), a.max(b)]).collect();
    let used: BTreeSet<usize> = beams.iter().flatten().copied().collect();
    let used: Vec<usize> = used.into_iter().collect();
    let number = |knot: usize| used.iter().position(|&k| k == knot).unwrap_or(0);
    let points: Vec<Vec3> = used.iter().map(|&k| knots[k]).collect();
    let beams: String =
        beams.iter().map(|&[a, b]| format!("<b:beam v1=\"{}\" v2=\"{}\"/>", number(a), number(b))).collect();

    let mut objects = format!(
        "<object id=\"2\" name=\"dome\" pid=\"1\" pindex=\"3\"><mesh><vertices>{}</vertices><triangles/>\
         <b:beamlattice minlength=\"1\" radius=\"{}\" cap=\"butt\" o:ballmode=\"all\" o:ballradius=\"{}\">\
         <b:beams>{beams}</b:beams></b:beamlattice></mesh></object>\n",
        vertices(&points),
        bar / 2.0,
        bar
    );
    let mut items = String::from("<item objectid=\"2\"/>");
    let lowest = points.iter().map(|p| p.z).fold(f64::MAX, f64::min);
    let square = |half: f64, z: f64| {
        [(-half, -half), (half, -half), (half, half), (-half, half)].map(|(x, y)| Vec3::new(x, y, z))
    };
    objects += &slab(3, "foot", 3, &square(2.2 * bar, -1.6 * bar), &square(1.4 * bar, -1.05 * bar));
    for p in points.iter().filter(|p| p.z < lowest + 0.12 * radius) {
        items += &format!("<item objectid=\"3\" transform=\"1 0 0 0 1 0 0 0 1 {:.4} {:.4} {:.4}\"/>", p.x, p.y, p.z);
    }
    if panels {
        for (k, face) in faces.iter().enumerate().filter(|(k, _)| k % 4 == 1) {
            // Within the bars, and 10 mm thick
            let corners = face.map(|k| knots[k]);
            let middle = (corners[0] + corners[1] + corners[2]) * (1.0 / 3.0);
            let side = (corners[1] - corners[0]).length();
            let share = 1.0 - 1.3 * bar / (side * 0.288);
            let out = middle * (10.0 / middle.length());
            let low = corners.map(|c| middle + (c - middle) * share);
            let id = 10 + k as u32;
            objects += &slab(id, "panel", k / 4 % 3, &low, &low.map(|p| p + out));
            items += &format!("<item objectid=\"{id}\"/>");
        }
    }
    let colours: String =
        COLOURS.iter().map(|(name, code, _)| format!("<base name=\"{name}\" displaycolor=\"{code}\"/>")).collect();
    let space = "http://schemas.microsoft.com/3dmanufacturing";
    let model = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<model unit=\"millimeter\" xmlns=\"{space}/core/2015/02\" \
         xmlns:b=\"{space}/beamlattice/2017/02\" xmlns:o=\"{space}/beamlattice/balls/2020/07\" requiredextensions=\"b\">\n\
         <resources><basematerials id=\"1\">{colours}</basematerials>\n{objects}</resources><build>{items}</build></model>"
    );
    let types = "<?xml version=\"1.0\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
                 <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
                 <Default Extension=\"model\" ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\"/></Types>";
    let links = format!(
        "<?xml version=\"1.0\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
         <Relationship Id=\"r1\" Target=\"/3D/dome.model\" Type=\"{space}/2013/01/3dmodel\"/></Relationships>"
    );
    let file = |name, text: &'static str| zip::File { name, data: text.as_bytes(), compressed: true };
    Ok(zip::write(&[
        file("[Content_Types].xml", types),
        zip::File { name: "_rels/.rels", data: links.as_bytes(), compressed: true },
        zip::File { name: "3D/dome.model", data: model.as_bytes(), compressed: true },
    ])?)
}
