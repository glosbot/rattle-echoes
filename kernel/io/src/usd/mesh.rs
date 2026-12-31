// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A body as a mesh with its looks.

use super::text::{Names, Text, add_short, add_three, real};
use crate::{Error, Look, Part, Scene};
use body::{Body, Face, Topology, topology};
use geom::{DISTANCE, Surface};
use num::Vec3;
use std::collections::{BTreeMap, BTreeSet};

/// Up to this distance from the origin, in millimetres, a number of 32 bits is within 0.00006 mm. A body that reaches
/// further gets its points around its own middle.
const NEAR: f64 = 1024.0;

/// Writes the looks of a part and its mesh into the object at `path`, which is open. Returns why the normals are only
/// those of the triangles, where that is so.
pub(super) fn write(out: &mut Text, scene: &Scene, part: &Part, path: &str) -> Result<Option<String>, Error> {
    let found = topology(scene.shapes, part.body);
    let mesh = &part.body.mesh;
    let (normals, note) = match &found {
        Ok(found) => (smooth(scene, part.body, found), None),
        Err(error) if part.faces.is_empty() => {
            (flat(part.body), Some(format!("{} has the normals of its triangles. {error}", part.name)))
        }
        Err(error) => return Err(Error::new(part.name, error.to_string())),
    };
    // A face that is named twice has the last look
    let looks: BTreeMap<u32, usize> = part.faces.iter().copied().collect();
    let mut subsets: BTreeMap<usize, Vec<u32>> = BTreeMap::new();
    for (&face, &look) in &looks {
        let faces = found.as_ref().map_or(&[][..], |found| &found.faces);
        let Some(face) = faces.get(face as usize) else {
            return Err(Error::new(part.name, format!("there is no face {face} that could have a look")));
        };
        subsets.entry(look).or_default().extend(&face.triangles);
    }

    let mut names = Names::default();
    names.take("Looks", "");
    let used: BTreeSet<usize> = part.look.iter().chain(looks.values()).copied().collect();
    let mut paths: BTreeMap<usize, String> = BTreeMap::new();
    if !used.is_empty() {
        let mut names = Names::default();
        out.open("def Scope", "Looks", "Looks", &[]);
        for number in used {
            let name = names.take(&scene.looks[number].color.name, "Look");
            let own = format!("{path}/Looks/{name}");
            material(out, &scene.looks[number], &name, &own);
            paths.insert(number, own);
        }
        out.close();
    }

    let name = names.take(part.name, "Mesh");
    let binds = |path: &String| format!("rel material:binding = <{path}>");
    const BINDS: &str = "prepend apiSchemas = [\"MaterialBindingAPI\"]";
    let about = if part.look.is_some() { vec![BINDS.to_string()] } else { Vec::new() };
    out.open("def Mesh", &name, part.name, &about);
    let (points, middle) = around_middle(&mesh.points);
    let mut limits = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
    for p in &points {
        for k in 0..3 {
            limits[0][k] = limits[0][k].min(p[k]);
            limits[1][k] = limits[1][k].max(p[k]);
        }
    }
    if !limits.iter().flatten().all(|number| number.is_finite()) {
        return Err(Error::new(part.name, "a point is too far away for a USD file"));
    }
    // One sees a surface body from both sides
    out.line(&format!("uniform bool doubleSided = {}", u8::from(!part.body.solid)));
    list(out, "float3[] extent", limits, add_three, "");
    list(out, "int[] faceVertexCounts", mesh.triangles.iter().map(|_| 3), add_whole, "");
    list(out, "int[] faceVertexIndices", mesh.triangles.iter().flatten().copied(), add_whole, "");
    if let Some(look) = part.look {
        out.line(&binds(&paths[&look]));
    }
    list(out, "normal3f[] normals", normals.into_iter().flatten(), add_three, " (interpolation = \"faceVarying\")");
    out.line("uniform token orientation = \"rightHanded\"");
    list(out, "point3f[] points", points, add_three, "");
    if let Some(look) = part.look {
        // For viewers that know no materials
        let color = &scene.looks[look].color;
        list(out, "color3f[] primvars:displayColor", [light(color.rgb)], add_three, "");
        list(out, "float[] primvars:displayOpacity", [color.opacity as f32], add_short, "");
    }
    out.line("uniform token subdivisionScheme = \"none\"");
    if !subsets.is_empty() {
        out.line("uniform token subsetFamily:materialBind:familyType = \"nonOverlapping\"");
    }
    if let Some(p) = middle {
        out.line(&format!("double3 xformOp:translate = ({}, {}, {})", real(p.x), real(p.y), real(p.z)));
        out.line("uniform token[] xformOpOrder = [\"xformOp:translate\"]");
    }
    let mut names = Names::default();
    for (look, mut triangles) in subsets {
        triangles.sort_unstable();
        let real = format!("faces {}", scene.looks[look].color.name);
        let name = names.take(&real, "");
        out.open("def GeomSubset", &name, &real, &[BINDS.to_string()]);
        out.line("uniform token elementType = \"face\"");
        out.line("uniform token familyName = \"materialBind\"");
        list(out, "int[] indices", triangles, add_whole, "");
        out.line(&binds(&paths[&look]));
        out.close();
    }
    out.close();
    Ok(note)
}

fn add_whole(out: &mut String, number: u32) {
    out.push_str(&number.to_string());
}

/// A line with a list of values, and what comes behind it.
fn list<T>(
    out: &mut Text,
    name: &str,
    values: impl IntoIterator<Item = T>,
    add: impl Fn(&mut String, T),
    behind: &str,
) {
    out.indent();
    out.text.push_str(name);
    out.text.push_str(" = [");
    for (number, value) in values.into_iter().enumerate() {
        if number > 0 {
            out.text.push_str(", ");
        }
        add(&mut out.text, value);
    }
    out.text.push(']');
    out.text.push_str(behind);
    out.text.push('\n');
}

/// The points with 32 bits, and how far they were moved for that: not at all near the origin.
fn around_middle(points: &[Vec3]) -> (Vec<[f32; 3]>, Option<Vec3>) {
    let short = |p: Vec3| [p.x as f32, p.y as f32, p.z as f32];
    if points.iter().all(|p| p.x.abs().max(p.y.abs()).max(p.z.abs()) <= NEAR) {
        return (points.iter().map(|&p| short(p)).collect(), None);
    }
    let (mut low, mut high) = (points[0], points[0]);
    for p in points {
        low = Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
        high = Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
    }
    // Whole millimetres are easier to read
    let middle = low + (high - low) / 2.0;
    let middle = Vec3::new(middle.x.round(), middle.y.round(), middle.z.round());
    (points.iter().map(|&p| short(p - middle)).collect(), Some(middle))
}

/// A part of a colour of a screen as an amount of light, which is what USD wants.
fn light(rgb: [f64; 3]) -> [f32; 3] {
    let one = |part: f64| if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) };
    // The last digit of a power is not the same on every computer
    rgb.map(|part| ((one(part) * 1e6).round() / 1e6) as f32)
}

fn material(out: &mut Text, look: &Look, name: &str, path: &str) {
    out.open("def Material", name, &look.color.name, &[]);
    out.line(&format!("token outputs:surface.connect = <{path}/Surface.outputs:surface>"));
    out.open("def Shader", "Surface", "Surface", &[]);
    out.line("uniform token info:id = \"UsdPreviewSurface\"");
    list_of_one(out, "color3f inputs:diffuseColor", |text| add_three(text, light(look.color.rgb)));
    for (name, number) in [("metallic", look.metalness), ("opacity", look.color.opacity), ("roughness", look.roughness)]
    {
        list_of_one(out, &format!("float inputs:{name}"), |text| add_short(text, number as f32));
    }
    out.line("token outputs:surface");
    out.close();
    out.close();
}

fn list_of_one(out: &mut Text, name: &str, add: impl Fn(&mut String)) {
    let mut line = format!("{name} = ");
    add(&mut line);
    out.line(&line);
}

/// The normals of the exact surfaces at the corners of each triangle.
fn smooth(scene: &Scene, body: &Body, found: &Topology) -> Vec<[[f32; 3]; 3]> {
    let mut normals = flat(body);
    for face in &found.faces {
        on_face(&mut normals, face, &scene.shapes.surfaces[face.surface as usize], body);
    }
    normals
}

fn on_face(normals: &mut [[[f32; 3]; 3]], face: &Face, surface: &Surface, body: &Body) {
    if let Surface::Plane { frame } = surface {
        let normal = short(if face.reversed { -frame.z } else { frame.z });
        face.triangles.iter().for_each(|&t| normals[t as usize] = [normal; 3]);
        return;
    }
    let finder = if let Surface::Spline(spline) = surface { Some(spline.finder()) } else { None };
    let normal = |p: Vec3| {
        let foot = finder.as_ref().map_or_else(|| surface.nearest(p), |finder| finder.nearest(p));
        surface.normal(foot.u, foot.v).map(|normal| short(if face.reversed { -normal } else { normal }))
    };
    let tip = match surface {
        Surface::Cone { frame, radius, half_angle } => Some(frame.origin - frame.z * (radius / half_angle.tan())),
        _ => None,
    };
    let mut known: BTreeMap<u32, Option<[f32; 3]>> = BTreeMap::new();
    for &t in &face.triangles {
        let corners = body.mesh.triangles[t as usize];
        let points = corners.map(|corner| body.mesh.points[corner as usize]);
        for k in 0..3 {
            // The tip of a cone has no normal: each triangle there has that of its middle
            let own = if tip.is_some_and(|tip| (points[k] - tip).length() < DISTANCE) {
                normal((points[0] + points[1] + points[2]) / 3.0)
            } else {
                *known.entry(corners[k]).or_insert_with(|| normal(points[k]))
            };
            if let Some(own) = own {
                normals[t as usize][k] = own;
            }
        }
    }
}

/// The normals of the triangles themselves.
fn flat(body: &Body) -> Vec<[[f32; 3]; 3]> {
    let normal = |corners: &[u32; 3]| {
        let [a, b, c] = corners.map(|corner| body.mesh.points[corner as usize]);
        [short((b - a).cross(c - a).unit().unwrap_or(Vec3::Z)); 3]
    };
    body.mesh.triangles.iter().map(normal).collect()
}

/// To a millionth, `+ 0.0` turns -0 into 0.
fn short(v: Vec3) -> [f32; 3] {
    [v.x, v.y, v.z].map(|x| ((x * 1e6).round() / 1e6 + 0.0) as f32)
}
