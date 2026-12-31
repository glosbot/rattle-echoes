// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A small reader of USD files as text: only what the designs write, and the way from there to the meshes of a viewer.

use echoes_kernel::{Error, Matrix, Result, Vec3};

/// An object of a USD file with what stands in it.
#[derive(Clone, Debug, Default)]
pub(super) struct Prim {
    kind: String,
    name: String,
    /// Its real name, where that is no valid one.
    real: String,
    /// The object whose content it shows.
    shows: String,
    place: Option<Matrix>,
    /// The name of the material that it is bound to.
    look: String,
    points: Vec<Vec3>,
    /// The corners of a mesh, or the triangles of a set of faces.
    numbers: Vec<usize>,
    inside: Vec<Prim>,
}

/// A mesh as a viewer finds it.
#[derive(Clone, Debug)]
pub(super) struct Found {
    /// The names from the scene down to the mesh.
    pub names: Vec<String>,
    pub place: Matrix,
    /// The volume inside its triangles at that place.
    pub volume: f64,
    /// The name of a look, and the triangles that have it.
    pub looks: Vec<(String, Vec<usize>)>,
}

fn broken(line: &str) -> Error {
    Error::argument(format!("cannot read this line: {line}"))
}

/// All numbers in a line behind its `=`.
fn numbers(line: &str) -> Vec<f64> {
    let values = line.split_once(" = ").map_or("", |(_, values)| values);
    let is_number = |c: char| c.is_ascii_digit() || "+-.e".contains(c);
    values.split(|c| !is_number(c)).filter_map(|word| word.parse().ok()).collect()
}

/// The text of a USD file as the tree of its objects. Each statement has a line of its own there.
pub(super) fn read(data: &[u8]) -> Result<Prim> {
    let text = std::str::from_utf8(data).map_err(|_| Error::argument("the file is not text"))?;
    // The open objects, the outermost first
    let mut open = vec![Prim::default()];
    for line in text.lines().map(str::trim) {
        let quoted = || line.split('"').nth(1).unwrap_or_default().to_string();
        let path = || line.split(['<', '>']).nth(1).unwrap_or_default().to_string();
        let three = || numbers(line).chunks(3).map(|c| Vec3::new(c[0], c[1], c[2])).collect::<Vec<_>>();
        if line.starts_with("def ") || line.starts_with("class ") {
            let kind = line.split(' ').nth(1).ok_or_else(|| broken(line))?.to_string();
            open.push(Prim { kind, name: quoted(), ..Prim::default() });
            continue;
        }
        if line == "}" && open.len() > 1 {
            let done = open.pop().ok_or_else(|| broken(line))?;
            open.last_mut().ok_or_else(|| broken(line))?.inside.push(done);
            continue;
        }
        let now = open.last_mut().ok_or_else(|| broken(line))?;
        if line.starts_with("displayName") {
            now.real = quoted();
        } else if line.starts_with("prepend references") {
            now.shows = path();
        } else if line.starts_with("matrix4d") {
            let n = numbers(line);
            let row = |i: usize| Vec3::new(n[i], n[i + 1], n[i + 2]);
            now.place = (n.len() == 16).then(|| Matrix { x: row(0), y: row(4), z: row(8), origin: row(12) });
        } else if line.starts_with("rel material:binding") {
            now.look = path().rsplit('/').next().unwrap_or_default().to_string();
        } else if line.starts_with("point3f[] points") {
            now.points = three();
        } else if line.starts_with("int[] faceVertexIndices") || line.starts_with("int[] indices") {
            now.numbers = numbers(line).into_iter().map(|n| n as usize).collect();
        }
    }
    // A dictionary in the head of the file ends with a brace too, but opens nothing
    if open.len() == 1 { open.pop().ok_or_else(|| broken("")) } else { Err(broken("the end of the file")) }
}

impl Prim {
    /// How many objects of a kind the file has.
    pub fn count(&self, kind: &str) -> usize {
        usize::from(self.kind == kind) + self.inside.iter().map(|one| one.count(kind)).sum::<usize>()
    }

    fn at(&self, path: &str) -> Option<&Prim> {
        path.split('/').skip(1).try_fold(self, |now, name| now.inside.iter().find(|one| one.name == name))
    }

    /// The meshes that a viewer draws, each at its place. What stands under `Parts` is only shown by others.
    pub fn found(&self) -> Result<Vec<Found>> {
        let mut found = Vec::new();
        self.walk(self, &[], Matrix::IDENTITY, &mut found)?;
        Ok(found)
    }

    fn walk(&self, now: &Prim, above: &[String], around: Matrix, found: &mut Vec<Found>) -> Result<()> {
        let place = now.place.map_or(around, |place| place.then(&around));
        let mut names = above.to_vec();
        if !now.name.is_empty() {
            names.push(if now.real.is_empty() { now.name.clone() } else { now.real.clone() });
        }
        if now.kind == "Mesh" {
            let set = |one: &&Prim| one.kind == "GeomSubset";
            let mut looks: Vec<_> =
                now.inside.iter().filter(set).map(|one| (one.look.clone(), one.numbers.clone())).collect();
            let mut free = vec![true; now.numbers.len() / 3];
            looks.iter().flat_map(|look| &look.1).for_each(|t| free[*t] = false);
            looks.push((now.look.clone(), (0..free.len()).filter(|t| free[*t]).collect()));
            let corner = |k: usize| place.point(now.points[now.numbers[k]]);
            let six = |t: usize| corner(3 * t).dot(corner(3 * t + 1).cross(corner(3 * t + 2)));
            let volume = (0..free.len()).map(six).sum::<f64>() / 6.0 * place.determinant().signum();
            found.push(Found { names, place, volume, looks });
            return Ok(());
        }
        let shown =
            if now.shows.is_empty() { None } else { Some(self.at(&now.shows).ok_or_else(|| broken(&now.shows))?) };
        for one in now.inside.iter().chain(shown.iter().flat_map(|one| &one.inside)) {
            if one.kind != "Scope" {
                self.walk(one, &names, place, found)?;
            }
        }
        Ok(())
    }
}
