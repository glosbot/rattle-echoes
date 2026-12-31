// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A volcano island as a layer model: contour lines of the terrain mesh, each layer a sheet cut to its outline.

use crate::draw::{level, line, polygon, raise, together, wires};
use crate::meshes::mesh_boolean::facet::{ngon, rings, shifted};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::meshes::outlines::{Outline, Skin, regions, slices};
use echoes_kernel::{Body, Error, Frame, Mesh, Result, Shapes, Vec3, measure};

pub(super) const EXAMPLE: Example = Example {
    key: "island",
    name: "Island as a model of stacked sheets",
    about: "A volcano island is given as a terrain mesh. Level planes cut it into outlines, which are the contour lines \
            of a map, and each outline cut from a sheet of the same height gives a layer model of the island.",
    look_at: "Left the terrain mesh with its contour lines, right the sheets stacked: the crater shows as a ring with a \
              hole. Change the thickness of the sheets, the height of the volcano, or lift the sheets apart.",
    variants: &["as outlines"],
    settings: &[
        Setting::length("sheet", "Thickness of a sheet", 4.0, 3.0, 6.0),
        Setting::length("peak", "Height of the volcano", 30.0, 20.0, 40.0),
        Setting::length("apart", "Sheets lifted apart", 0.0, 0.0, 6.0),
    ],
    build,
};

const RADIUS: f64 = 55.0;
const AROUND: u32 = 56;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (sheet, peak, apart) = (values.number("sheet")?, values.number("peak")?, values.number("apart")?);
    stage.step("Terrain", "A round piece of land as a closed mesh: a volcano with its crater and a smaller hill.");
    let land = terrain(&mut stage.shapes, peak)?;
    let left = Vec3::X * -(RADIUS + 8.0);
    let right = Vec3::X * (RADIUS + 8.0);
    let shown = shifted(&mut stage.shapes, &land, left)?;
    stage.show("Terrain mesh", Look::Grey, shown)?;
    let mesh = &land.mesh;
    let top = mesh.points.iter().fold(0.0f64, |top, p| top.max(p.z));

    stage.step("Contour lines", "Planes one sheet apart cut the mesh; their outlines are drawn onto it.");
    let heights: Vec<f64> = (1..).map(|i| sheet * f64::from(i)).take_while(|h| *h < top).collect();
    let mut drawn = Vec::new();
    let mut length = 0.0;
    for outline in slices(mesh, &Frame::WORLD, &heights, Skin::Below)?.iter().flatten() {
        length += outline.length();
        let points = &outline.points;
        for i in 0..points.len() {
            drawn.push(line(points[i] + left, points[(i + 1) % points.len()] + left)?);
        }
    }
    stage.note("Length of the contour lines", length, "mm");
    let wire = wires(&mut stage.shapes, &drawn, 0.8)?;
    stage.mark("Contour lines", wire)?;
    let volume = measure(&stage.shapes, &land)?.volume;
    stage.proof("Volume from the areas of the slices", integral(mesh)?, "mm³", volume);

    stage.step("Sheets", "Each sheet is cut along the outline at the middle of its height and stacked.");
    // A sheet whose middle is above the summit would be left out.
    let middles: Vec<f64> = (0..).map(|i| sheet * (f64::from(i) + 0.5)).take_while(|h| *h < top - 0.6).collect();
    let mut stacked = 0.0;
    let mut flat_area = 0.0;
    let mut pieces = 0;
    for (i, outlines) in slices(mesh, &Frame::WORLD, &middles, Skin::Below)?.iter().enumerate() {
        let flat: Vec<Outline> = outlines.iter().map(cleaned).collect();
        let mut layer = Vec::new();
        for region in regions(&flat, &Frame::WORLD)? {
            flat_area += region.area(Vec3::Z);
            let mut borders = vec![polygon(&region.outer.points)?];
            for hole in &region.holes {
                borders.push(polygon(&hole.points)?);
            }
            let up = i as f64 * (sheet + apart);
            let body = raise(&mut stage.shapes, &level(up), &borders, sheet)?;
            stacked += measure(&stage.shapes, &body)?.volume;
            layer.push(shifted(&mut stage.shapes, &body, right)?);
        }
        pieces += layer.len();
        let share = middles[i] / top;
        let look = match share {
            s if s < 0.12 => Look::Blue,
            s if s < 0.35 => Look::Green,
            s if s < 0.55 => Look::Yellow,
            s if s < 0.75 => Look::Wood,
            s if s < 0.9 => Look::Grey,
            _ => Look::White,
        };
        stage.show(format!("Sheet {}", i + 1), look, together(&layer)?)?;
    }
    stage.note("Sheets", middles.len() as f64, "");
    stage.note("Pieces to cut", pieces as f64, "");
    stage.note("Area of sheet material", flat_area, "mm²");
    stage.proof("Volume of all pieces", stacked, "mm³", flat_area * sheet);
    stage.note("Volume of the terrain", volume, "mm³");
    Ok(())
}

/// The outline in the plane of a sketch, without points closer together than a saw can follow.
fn cleaned(outline: &Outline) -> Outline {
    let mut points: Vec<Vec3> = Vec::new();
    for p in &outline.points {
        let p = Vec3::new(p.x, p.y, 0.0);
        if points.last().is_none_or(|last| (p - *last).length() > 0.05) {
            points.push(p);
        }
    }
    if points.len() > 1 && (points[0] - points[points.len() - 1]).length() <= 0.05 {
        points.pop();
    }
    Outline { points, closed: outline.closed }
}

/// The volume from slices: between the heights of two corners the area of a slice is a parabola, which two slices give
/// exactly.
fn integral(mesh: &Mesh) -> Result<f64> {
    let mut steps: Vec<f64> = mesh.points.iter().map(|p| p.z).collect();
    steps.sort_by(f64::total_cmp);
    steps.dedup_by(|a, b| *a - *b < 1e-9);
    let pairs: Vec<f64> = steps
        .windows(2)
        .flat_map(|e| [-1.0, 1.0].map(|side| (e[0] + e[1]) / 2.0 + side * (e[1] - e[0]) / 12f64.sqrt()))
        .collect();
    let areas: Vec<f64> = slices(mesh, &Frame::WORLD, &pairs, Skin::Below)?
        .iter()
        .map(|outlines| outlines.iter().map(|outline| outline.area(Vec3::Z)).sum())
        .collect();
    if areas.len() != pairs.len() {
        return Err(Error::broken("a slice is missing"));
    }
    Ok(steps.windows(2).zip(areas.chunks(2)).map(|(e, a)| (e[1] - e[0]) * (a[0] + a[1]) / 2.0).sum())
}

/// The height of the land over a place: a volcano with a flat rim and a flat crater floor, and beside it a hill with a
/// flat top, so that no plane meets a sharp summit and cuts a speck off it.
fn height(x: f64, y: f64, peak: f64) -> f64 {
    let (dx, dy) = (x + 11.0, y - 7.0);
    let away = dx.hypot(dy);
    // Bays and headlands: the volcano reaches farther in some directions than in others.
    let round = away * (1.0 + 0.14 * (3.0 * dy.atan2(dx) + 1.0).sin());
    let cone = (1.45 * peak * (-(round / 25.0).powi(2)).exp()).min(peak);
    let crater = 0.55 * peak + 0.45 * peak * ((away - 5.0) / 3.5).clamp(0.0, 1.0);
    let volcano = cone.min(crater);
    let far = (x - 17.0).hypot(y + 13.0);
    let hill = (0.85 * peak * (-(far / 17.0).powi(2)).exp()).min(0.53 * peak);
    // The sea floor around stays flat.
    let shore = 1.0 - (x.hypot(y) / RADIUS).powi(8);
    3.2 + volcano.max(hill) * shore.max(0.0)
}

/// Rings of points from the bottom edge up the side and then inwards over the land to a point in the middle.
fn terrain(shapes: &mut Shapes, peak: f64) -> Result<Body> {
    let ring = |r: f64, lift: &dyn Fn(f64, f64) -> f64| -> Vec<Vec3> {
        ngon(Vec3::ZERO, r, AROUND, 0.0).into_iter().map(|p| Vec3::new(p.x, p.y, lift(p.x, p.y))).collect()
    };
    let land = |x: f64, y: f64| height(x, y, peak);
    let mut all = vec![ring(RADIUS, &|_, _| 0.0)];
    for k in (1..=17).rev() {
        all.push(ring(RADIUS * f64::from(k) / 17.0, &land));
    }
    all.push(vec![Vec3::new(0.0, 0.0, land(0.0, 0.0))]);
    rings(shapes, &all)
}
