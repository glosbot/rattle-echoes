// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies with exact surfaces, made by hand.

use body::{Body, Mesh, Shapes, cut, join};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Matrix, Vec3};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, TAU};
use std::sync::Arc;

pub fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A solid that an outline leaves behind when it turns around the z axis. Each piece of the outline has its surface and
/// its points as distance from the axis and height; it begins where the last one ends. The outline goes from the axis
/// back to the axis, with the body on its left.
pub fn turned(shapes: &mut Shapes, sides: u32, pieces: &[(Surface, Vec<[f64; 2]>)]) -> Body {
    let mut mesh = Mesh::default();
    let row = |mesh: &mut Mesh, [out, z]: [f64; 2]| {
        let first = mesh.points.len() as u32;
        let count = if out == 0.0 { 1 } else { sides };
        mesh.points.extend((0..count).map(|i| {
            let (sin, cos) = (TAU * i as f64 / sides as f64).sin_cos();
            v(out * cos, out * sin, z)
        }));
        (first, count)
    };
    let mut last = row(&mut mesh, pieces[0].1[0]);
    for (surface, points) in pieces {
        let number = shapes.number(surface.clone());
        for &point in &points[1..] {
            let next = row(&mut mesh, point);
            for i in 0..sides {
                let at = |(first, count): (u32, u32), i: u32| first + i % count;
                for t in [[at(last, i), at(last, i + 1), at(next, i + 1)], [at(last, i), at(next, i + 1), at(next, i)]]
                {
                    if t[0] != t[1] && t[1] != t[2] && t[2] != t[0] {
                        mesh.triangles.push(t);
                        mesh.surfaces.push(number);
                    }
                }
            }
            last = next;
        }
    }
    mesh.check().unwrap();
    Body { mesh, solid: true }
}

pub fn at_height(z: f64) -> Frame {
    Frame { origin: v(0.0, 0.0, z), ..Frame::WORLD }
}

fn level(z: f64) -> Surface {
    Surface::Plane { frame: at_height(z) }
}

pub fn cuboid(shapes: &mut Shapes, low: Vec3, high: Vec3) -> Body {
    let at = |k: usize| {
        let pick = |bit: usize, low: f64, high: f64| if k >> bit & 1 == 0 { low } else { high };
        v(pick(0, low.x, high.x), pick(1, low.y, high.y), pick(2, low.z, high.z))
    };
    let mut mesh = Mesh { points: (0..8).map(at).collect(), ..Mesh::default() };
    // Corners and normal of each side
    let sides = [
        ([0, 2, 3, 1], -Vec3::Z),
        ([4, 5, 7, 6], Vec3::Z),
        ([0, 1, 5, 4], -Vec3::Y),
        ([2, 6, 7, 3], Vec3::Y),
        ([0, 4, 6, 2], -Vec3::X),
        ([1, 3, 7, 5], Vec3::X),
    ];
    for ([a, b, c, d], normal) in sides {
        let frame = Frame::around(mesh.points[a as usize], normal).unwrap();
        let surface = shapes.number(Surface::Plane { frame });
        mesh.triangles.extend([[a, b, c], [a, c, d]]);
        mesh.surfaces.extend([surface; 2]);
    }
    Body { mesh, solid: true }
}

pub fn bar(shapes: &mut Shapes, radius: f64, low: f64, high: f64) -> Body {
    let side = Surface::Cylinder { frame: Frame::WORLD, radius };
    let (below, above) = (level(low), level(high));
    let ends = [vec![[0.0, low], [radius, low]], vec![[radius, high], [0.0, high]]];
    let [bottom, top] = ends;
    turned(shapes, 128, &[(below, bottom), (side, vec![[radius, low], [radius, high]]), (above, top)])
}

/// Moved and turned, with new surfaces.
pub fn moved(shapes: &mut Shapes, body: &Body, by: &Matrix) -> Body {
    let mut body = body.clone();
    body.mesh.points.iter_mut().for_each(|p| *p = by.point(*p));
    for number in &mut body.mesh.surfaces {
        let surface = shapes.surfaces[*number as usize].moved(by).unwrap();
        *number = shapes.number(surface);
    }
    body
}

/// A plate of 40 x 30 x 6 mm with a hole of radius 5 and a countersink 2 mm deep.
pub fn plate(shapes: &mut Shapes) -> Body {
    let block = cuboid(shapes, v(-20.0, -15.0, 0.0), v(20.0, 15.0, 6.0));
    let sink = Surface::Cone { frame: at_height(4.0), radius: 5.0, half_angle: FRAC_PI_4 };
    let drill = turned(
        shapes,
        128,
        &[
            (level(-1.0), vec![[0.0, -1.0], [5.0, -1.0]]),
            (Surface::Cylinder { frame: Frame::WORLD, radius: 5.0 }, vec![[5.0, -1.0], [5.0, 4.0]]),
            (sink, vec![[5.0, 4.0], [8.0, 7.0]]),
            (level(7.0), vec![[8.0, 7.0], [0.0, 7.0]]),
        ],
    );
    cut(shapes, &block, &[&drill]).unwrap()
}

/// A knob: radius 6, 10 mm high, its upper rim round with a radius of 2.
pub fn knob(shapes: &mut Shapes) -> Body {
    let round = |i: i32| {
        let (sin, cos) = (FRAC_PI_2 * f64::from(i) / 48.0).sin_cos();
        [4.0 + 2.0 * cos, 8.0 + 2.0 * sin]
    };
    let mut rim: Vec<[f64; 2]> = (0..=48).map(round).collect();
    rim[48] = [4.0, 10.0];
    turned(
        shapes,
        192,
        &[
            (level(0.0), vec![[0.0, 0.0], [6.0, 0.0]]),
            (Surface::Cylinder { frame: Frame::WORLD, radius: 6.0 }, vec![[6.0, 0.0], [6.0, 8.0]]),
            (Surface::Torus { frame: at_height(8.0), major: 4.0, minor: 2.0 }, rim),
            (level(10.0), vec![[4.0, 10.0], [0.0, 10.0]]),
        ],
    )
}

pub fn ball(shapes: &mut Shapes, radius: f64) -> Body {
    let ring = |i: i32| {
        let (sin, cos) = (FRAC_PI_2 * f64::from(i) / 64.0).sin_cos();
        [if i.abs() == 64 { 0.0 } else { radius * cos }, radius * sin]
    };
    let side = Surface::Sphere { frame: Frame::WORLD, radius };
    turned(shapes, 128, &[(side, (-64..=64).map(ring).collect())])
}

/// A turned block with a bar through it at a slope and a round corner cut away: planes, arcs, ellipses and a pointed
/// cone.
pub fn odd(shapes: &mut Shapes) -> Body {
    let slope = 0.5f64;
    let (sin, cos) = slope.sin_cos();
    let lean = Matrix { x: v(cos, 0.0, -sin), y: Vec3::Y, z: v(sin, 0.0, cos), origin: v(1.0, 0.5, 0.0) };
    let block = cuboid(shapes, v(-12.0, -10.0, -4.0), v(12.0, 10.0, 4.0));
    let hole = bar(shapes, 3.0, -30.0, 30.0);
    let hole = moved(shapes, &hole, &lean);
    let bite = bar(shapes, 4.0, -9.0, 9.0);
    let bite = moved(shapes, &bite, &Matrix { origin: v(12.0, 10.0, 0.0), ..Matrix::IDENTITY });
    let body = cut(shapes, &block, &[&hole, &bite]).unwrap();
    let side = Surface::Cone { frame: at_height(-4.0), radius: 2.5, half_angle: -(0.25f64.atan()) };
    let spike =
        turned(shapes, 128, &[(level(-4.0), vec![[0.0, -4.0], [2.5, -4.0]]), (side, vec![[2.5, -4.0], [0.0, 6.0]])]);
    let spike = moved(shapes, &spike, &Matrix { origin: v(-8.0, -5.0, 6.0), ..Matrix::IDENTITY });
    let body = join(shapes, &[&body, &spike]).unwrap();
    let place = Matrix { x: v(0.0, 1.0, 0.0), y: v(0.0, 0.0, 1.0), z: v(1.0, 0.0, 0.0), origin: v(3.0, 4.0, 5.0) };
    moved(shapes, &body, &place)
}

/// A bar along z with this outline, which runs counter-clockwise, from z = 0 to 10.
pub fn prism(shapes: &mut Shapes, outline: &[[f64; 2]]) -> Body {
    let count = outline.len() as u32;
    let mut mesh = Mesh::default();
    for z in [0.0, 10.0] {
        mesh.points.extend(outline.iter().map(|p| v(p[0], p[1], z)));
    }
    let (floor, top) = (shapes.number(level(0.0)), shapes.number(level(10.0)));
    for i in 1..count - 1 {
        mesh.triangles.extend([[0, i + 1, i], [count, count + i, count + i + 1]]);
        mesh.surfaces.extend([floor, top]);
    }
    for i in 0..count {
        let next = (i + 1) % count;
        let (a, b) = (mesh.points[i as usize], mesh.points[next as usize]);
        let side = Surface::Plane { frame: Frame::around(a, (b - a).cross(Vec3::Z)).unwrap() };
        let side = shapes.number(side);
        mesh.triangles.extend([[i, next, count + next], [i, count + next, count + i]]);
        mesh.surfaces.extend([side; 2]);
    }
    mesh.check().unwrap();
    Body { mesh, solid: true }
}

/// A block of 8 x 6 x 10 mm with a slit from top to bottom. One wall of the slit is flat, the other one a part of a
/// cylinder with a radius of 0.2, and its corners are `width` apart: what a hole leaves that only just reaches beyond a
/// flat wall.
pub fn slit(shapes: &mut Shapes, width: f64) -> Body {
    let mut body = cuboid(shapes, Vec3::ZERO, v(8.0, 6.0, 10.0));
    let mesh = &mut body.mesh;
    let (floor, top) = (mesh.surfaces[0], mesh.surfaces[2]);
    // The triangles of floor and top come first
    mesh.triangles.drain(..4);
    mesh.surfaces.drain(..4);
    let middle = v(3.0 + width / 2.0, 3.0 + (0.04 - width * width / 4.0).sqrt(), 0.0);
    let round = shapes.number(Surface::Cylinder { frame: Frame { origin: middle, ..Frame::WORLD }, radius: 0.2 });
    let flat = shapes.number(Surface::Plane { frame: Frame::around(v(3.0, 3.0, 0.0), -Vec3::Y).unwrap() });
    for z in [0.0, 10.0] {
        mesh.points.extend([v(3.0, 3.0, z), v(3.0 + width, 3.0, z)]);
    }
    // The round wall has points of its own in the middle, 12 below and 13 above
    mesh.points.extend([0.0, 10.0].map(|z| v(middle.x, middle.y - 0.2, z)));
    let mut add = |surface: u32, triangles: &[[u32; 3]]| {
        mesh.triangles.extend(triangles);
        mesh.surfaces.extend(triangles.iter().map(|_| surface));
    };
    // The corners of the slit are 8 and 9 below, 10 and 11 above
    add(floor, &[[0, 9, 1], [0, 8, 12], [0, 12, 9], [1, 9, 3], [3, 8, 2], [3, 9, 8], [2, 8, 0]]);
    add(top, &[[4, 5, 11], [4, 11, 13], [4, 13, 10], [5, 7, 11], [7, 6, 10], [7, 10, 11], [6, 4, 10]]);
    add(round, &[[13, 11, 9], [13, 9, 12], [10, 13, 12], [10, 12, 8]]);
    add(flat, &[[11, 10, 8], [11, 8, 9]]);
    mesh.check().unwrap();
    body
}

/// A quarter of a ring: the way of its middle has a radius of 10, the pipe one of 2.
pub fn bend(shapes: &mut Shapes) -> Body {
    pipe(shapes, Surface::Torus { frame: Frame::WORLD, major: 10.0, minor: 2.0 }, false)
}

/// The whole ring on a torus, or on a spline surface that begins at y = 0 on the outside. With two holes where a bar
/// goes through, which lies along z from 4 to 16 before it is moved.
pub fn ring(shapes: &mut Shapes, is_spline: bool, bar_at: Option<Matrix>) -> Body {
    let mut surface = Surface::Torus { frame: Frame::WORLD, major: 10.0, minor: 2.0 };
    if is_spline {
        let frame = Frame { origin: v(10.0, 0.0, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        let circle = Segment { curve: Curve::Circle { frame, radius: 2.0 }, start: 0.0, end: TAU };
        surface = Surface::Spline(Arc::new(SplineSurface::revolved(&circle.to_spline(), &Frame::WORLD, 0.0, TAU)));
    }
    let ring = pipe(shapes, surface, true);
    let Some(place) = bar_at else { return ring };
    let hole = bar(shapes, 1.0, 4.0, 16.0);
    let hole = moved(shapes, &hole, &place);
    cut(shapes, &ring, &[&hole]).unwrap()
}

/// A vase 12 mm high, whose side is one spline surface around the axis that begins at y = 0. One side of
/// its hole lies there.
pub fn vase(shapes: &mut Shapes, has_hole: bool) -> Body {
    let points = vec![v(4.0, 0.0, 0.0), v(9.0, 0.0, 4.0), v(0.0, 0.0, 8.0), v(3.0, 0.0, 12.0)];
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    let outline = Spline { degree: 3, knots, points, weights: Vec::new() };
    let side = Surface::Spline(Arc::new(SplineSurface::revolved(&outline, &Frame::WORLD, 0.0, TAU)));
    let place = |i: i32| outline.point(f64::from(i) / 48.0);
    let rows = (0..=48).map(|i| [place(i).x, place(i).z]).collect();
    let whole = turned(
        shapes,
        128,
        &[(level(0.0), vec![[0.0, 0.0], [4.0, 0.0]]), (side, rows), (level(12.0), vec![[3.0, 12.0], [0.0, 12.0]])],
    );
    if !has_hole {
        return whole;
    }
    let hole = cuboid(shapes, v(1.0, 0.0, 5.0), v(9.0, 2.0, 7.0));
    cut(shapes, &whole, &[&hole]).unwrap()
}

/// A quarter of a ring with this surface, or all of it.
fn pipe(shapes: &mut Shapes, surface: Surface, is_whole: bool) -> Body {
    const SIDES: u32 = 96;
    const STEPS: u32 = 48;
    let steps = if is_whole { 4 * STEPS } else { STEPS };
    let rows = if is_whole { steps } else { steps + 1 };
    let mut mesh = Mesh::default();
    for step in 0..rows {
        let (sin, cos) = (FRAC_PI_2 * f64::from(step) / f64::from(STEPS)).sin_cos();
        for i in 0..SIDES {
            let (up, out) = (TAU * f64::from(i) / f64::from(SIDES)).sin_cos();
            mesh.points.push(v((10.0 + 2.0 * out) * cos, (10.0 + 2.0 * out) * sin, 2.0 * up));
        }
    }
    let pipe = shapes.number(surface);
    for step in 0..steps {
        for i in 0..SIDES {
            let at = |step: u32, i: u32| step % rows * SIDES + i % SIDES;
            let [a, b, c, d] = [at(step, i), at(step + 1, i), at(step + 1, i + 1), at(step, i + 1)];
            mesh.triangles.extend([[a, b, c], [a, c, d]]);
            mesh.surfaces.extend([pipe; 2]);
        }
    }
    if !is_whole {
        let first = shapes.number(Surface::Plane { frame: Frame::around(Vec3::ZERO, -Vec3::Y).unwrap() });
        let last = shapes.number(Surface::Plane { frame: Frame::around(Vec3::ZERO, -Vec3::X).unwrap() });
        for i in 1..SIDES - 1 {
            let end = STEPS * SIDES;
            mesh.triangles.extend([[0, i, i + 1], [end, end + i + 1, end + i]]);
            mesh.surfaces.extend([first, last]);
        }
    }
    mesh.check().unwrap();
    Body { mesh, solid: true }
}

/// A ball of radius 5 without what lies above `top`, and with a bar of radius `hole` cut out along z.
pub fn cut_ball(shapes: &mut Shapes, top: f64, hole: f64) -> Body {
    let whole = ball(shapes, 5.0);
    let lid = cuboid(shapes, v(-9.0, -9.0, top), v(9.0, 9.0, 9.0));
    let mut tools = vec![lid];
    if hole > 0.0 {
        tools.push(bar(shapes, hole, -9.0, 9.5));
    }
    cut(shapes, &whole, &tools.iter().collect::<Vec<_>>()).unwrap()
}
