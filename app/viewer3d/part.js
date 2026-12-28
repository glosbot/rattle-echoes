// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// Display geometry of one part, shared by all its components: smooth normals with sharp
// creases, the lines of the drawing (feature edges and silhouettes) and a tree for picking.
import * as THREE from '../vendor/three/build/three.module.js';
import { BVH } from './bvh.js';
import { byLook, looksOf } from './facelooks.js';
import { CREASE, buildTopology, facets, planeAreas, smoothFaces } from './folds.js';

export class Part {
  /**
   * @param {Float32Array} positions x, y, z per vertex, mm
   * @param {ArrayLike<number>|null} indices three per triangle, or null for a triangle soup
   * @param {{ normals?: Float32Array, faces?: ArrayLike<number>, lines?: Float32Array, edgeOf?: ArrayLike<number>, model?: object }} given
   *   what the file already brings: normals and face numbers per vertex, edge segments (6 numbers each) with the
   *   number of the edge of each, and what is known about these faces and edges: { basis, withinMm, faces, edges };
   *   layered: thin parts lie on each other here, as on a roof. Then no face is moved back behind its lines, as from
   *   afar that is more than such a part is thick
   */
  constructor(positions, indices, given = {}) {
    if (!positions?.length || positions.length % 3) throw new Error('A part needs positions, three numbers per vertex.');
    const count = indices ? indices.length : positions.length / 3;
    if (count < 3 || count % 3) throw new Error('A part needs whole triangles.');
    let corner = new Uint32Array(indices ?? count), starts = [];
    if (!indices) for (let i = 0; i < count; i++) corner[i] = i;
    /** The names of the looks that single faces have. Each is a group of the geometry, after that of the other faces. */
    this.looks = looksOf(given.model);
    if (this.looks.length) ({ corner, starts } = byLook(corner, given.faces, given.model));
    this.triangles = count / 3;
    this.topology = buildTopology(positions, corner);

    const geometry = this.geometry = new THREE.BufferGeometry();
    if (given.normals) {
      geometry.setAttribute('position', new THREE.BufferAttribute(positions, 3));
      geometry.setAttribute('normal', new THREE.BufferAttribute(given.normals, 3));
      geometry.setIndex(new THREE.BufferAttribute(corner, 1));
    } else {
      const smooth = creasedNormals(this.topology, planeAreas(this.topology));
      geometry.setAttribute('position', new THREE.BufferAttribute(smooth.positions, 3));
      geometry.setAttribute('normal', new THREE.BufferAttribute(smooth.normals, 3));
      geometry.setIndex(new THREE.BufferAttribute(smooth.index, 1));
    }
    for (let i = 1; i < starts.length; i++) geometry.addGroup(starts[i - 1], starts[i] - starts[i - 1], i - 1);
    geometry.computeBoundingBox();
    const box = this.box = geometry.boundingBox;
    geometry.boundingSphere = box.getBoundingSphere(new THREE.Sphere());

    /** Number of the smooth face each triangle belongs to. */
    this.faces = given.faces ? new Uint32Array(this.triangles) : smoothFaces(this.topology);
    if (given.faces) for (let t = 0; t < this.triangles; t++) this.faces[t] = given.faces[corner[t * 3]];
    this.open = this.topology.open;
    this.layered = !!given.layered;
    this.lines = lineGeometry(this.topology, given.lines);
    /** Faces and edges as the scene names them, or null; `topology` is only read from the triangles. */
    this.model = given.model ?? null;
    this.edgeOf = given.edgeOf ?? [];
    this.shapes = new Map(); // single faces and edges, for the highlight
    this.lines.boundingSphere = geometry.boundingSphere;
  }

  /** The search in its triangles. The first picture does without it, so it is made at the first search or after that picture. */
  get bvh() { return this._bvh ??= new BVH(this.topology); }

  /** 1 for each triangle that stands for a piece of a curved face. Only measuring asks for it, so it is found then. */
  get facet() { return this._facet ??= facets(this.topology); }

  dispose() {
    for (const g of [this.geometry, this.lines, ...this.shapes.values()]) g.dispose();
  }
}

// ---------- geometry ----------

/** Normals weighted by the size of the plane each triangle lies in, so flat faces stay flat next to a round. */
function creasedNormals({ points, vertex, faceNormal }, planeArea) {
  const corners = vertex.length, count = points.length / 3;
  const start = new Uint32Array(count + 1);
  for (let i = 0; i < corners; i++) start[vertex[i] + 1]++;
  for (let v = 0; v < count; v++) start[v + 1] += start[v];
  const around = new Uint32Array(corners), fill = start.slice();
  const angle = new Float32Array(corners);
  for (let i = 0; i < corners; i++) {
    around[fill[vertex[i]]++] = i;
    const t = i - (i % 3), a = vertex[i] * 3, b = vertex[t + ((i + 1) % 3)] * 3, c = vertex[t + ((i + 2) % 3)] * 3;
    const ux = points[b] - points[a], uy = points[b + 1] - points[a + 1], uz = points[b + 2] - points[a + 2];
    const vx = points[c] - points[a], vy = points[c + 1] - points[a + 1], vz = points[c + 2] - points[a + 2];
    const l = Math.sqrt((ux * ux + uy * uy + uz * uz) * (vx * vx + vy * vy + vz * vz));
    angle[i] = l ? Math.acos(Math.min(1, Math.max(-1, (ux * vx + uy * vy + uz * vz) / l))) : 0;
  }

  const positions = [], normals = [], index = new Uint32Array(corners);
  for (let v = 0; v < count; v++) {
    const first = normals.length / 3;
    for (let j = start[v]; j < start[v + 1]; j++) {
      const i = around[j], f = ((i / 3) | 0) * 3;
      const fx = faceNormal[f], fy = faceNormal[f + 1], fz = faceNormal[f + 2];
      let x = 0, y = 0, z = 0;
      for (let k = start[v]; k < start[v + 1]; k++) {
        const g = ((around[k] / 3) | 0) * 3;
        if (fx * faceNormal[g] + fy * faceNormal[g + 1] + fz * faceNormal[g + 2] < CREASE) continue;
        const w = planeArea[g / 3] * angle[around[k]];
        x += w * faceNormal[g]; y += w * faceNormal[g + 1]; z += w * faceNormal[g + 2];
      }
      const l = Math.hypot(x, y, z);
      if (l > 0) { x /= l; y /= l; z /= l; } else { x = fx; y = fy; z = fz; }
      let out = first;
      for (; out < normals.length / 3; out++) {
        if (normals[out * 3] * x + normals[out * 3 + 1] * y + normals[out * 3 + 2] * z > 0.99999) break;
      }
      if (out === normals.length / 3) {
        normals.push(x, y, z);
        positions.push(points[v * 3], points[v * 3 + 1], points[v * 3 + 2]);
      }
      index[i] = out;
    }
  }
  return { positions: Float32Array.from(positions), normals: Float32Array.from(normals), index };
}

/**
 * One quad per segment, widened on the screen by the line shader. First the feature edges, always
 * drawn; then the edges inside curved faces with the normals of both sides, drawn only where they
 * are the silhouette.
 */
function lineGeometry({ points, faceNormal, edges, feature, curved }, given) {
  const known = given ? given.length / 6 : feature.length;
  const count = known + curved.length;
  const data = new Float32Array(count * 12);
  if (given) for (let i = 0; i < known; i++) data.set(given.subarray(i * 6, i * 6 + 6), i * 12);
  const list = given ? curved : feature.concat(curved);
  const offset = given ? known : 0;
  for (let i = 0; i < list.length; i++) {
    const e = list[i], o = (offset + i) * 12;
    for (let k = 0; k < 3; k++) {
      data[o + k] = points[edges[e] * 3 + k];
      data[o + 3 + k] = points[edges[e + 1] * 3 + k];
      if (offset + i < known) continue;
      data[o + 6 + k] = faceNormal[edges[e + 2] * 3 + k];
      data[o + 9 + k] = faceNormal[edges[e + 3] * 3 + k];
    }
  }
  const g = segmentQuads(data, count);
  g.userData = { segments: data, features: known };
  return g;
}

/** Geometry for the line shader: 12 numbers per segment (start, end, and the normals of both sides or 0). */
export function segmentQuads(data, count) {
  const g = new THREE.InstancedBufferGeometry();
  g.setAttribute('position', new THREE.BufferAttribute(new Float32Array([-1, 0, 0, 1, 0, 0, -1, 1, 0, 1, 1, 0]), 3));
  g.setIndex([0, 1, 2, 2, 1, 3]);
  const buffer = new THREE.InstancedInterleavedBuffer(data, 12);
  ['start', 'end', 'sideA', 'sideB'].forEach((name, i) => g.setAttribute(name, new THREE.InterleavedBufferAttribute(buffer, 3, i * 3)));
  g.instanceCount = count;
  return g;
}
