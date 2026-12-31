// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// Reading the parts of a scene from a GLB file.
import * as THREE from '../vendor/three/build/three.module.js';
import { GLTFLoader } from '../vendor/three/examples/jsm/loaders/GLTFLoader.js';
import { looksOf } from './facelooks.js';
import { join } from './join.js';
import { Part } from './part.js';
import { agree } from './topology.js';

const V3 = THREE.Vector3;

/**
 * @param {ArrayBuffer} data the file
 * @param {{ joined?: boolean | string, only?: (extras: object) => boolean }} how joined: parts between which the file makes no difference are one, as join.js says; a text is
 *   the name of an extra: the parts of one material for which it is the same are one. only: whether a part is read at all, by its extras
 * @returns {Promise<{ about: object|null, parts: { id, name, part: Part, matrix, material, meta, look, faceLooks, visible, designed }[] }>}
 *   about: what the file says about itself, its `asset.extras`; components of one part share its geometry; look: of the
 *   part; faceLooks: a Map with those that single faces have, by their names; designed: the opacity that the design sets,
 *   0 to 1
 */
export async function readScene(data, url, { joined = false, only = null } = {}) {
  ownDataOnly(data, url);
  if (only) data = fewer(data, only);
  const { scene, parser } = await new GLTFLoader().parseAsync(data, ''), { nodes, meshes, materials = [] } = parser.json;
  scene.updateMatrixWorld(true);
  let found = [];
  scene.traverse((node) => {
    const at = parser.associations.get(node);
    if (at?.nodes === undefined) return;
    const own = [node, ...node.children.filter((c) => parser.associations.get(c)?.nodes === undefined)];
    const mesh = own.find((o) => o.isMesh);
    if (mesh) found.push({ node, mesh, edges: own.find((o) => o.isLineSegments), id: node.userData.component ?? nodes[at.nodes].name });
  });
  if (!found.length) throw new Error(`${url} holds no parts.`);
  for (const { node, id } of found) {
    const { opacity = 1 } = node.userData;
    sizeKept(node.matrixWorld, id);
    if (typeof opacity !== 'number' || !(opacity >= 0 && opacity <= 1)) throw new Error(`The opacity of ${id} is ${JSON.stringify(opacity)}, not a number from 0 to 1.`);
  }
  if (joined) found = join(found, joined === true ? undefined : joined);
  const shapes = new Map(), ids = new Set(), looks = new Map(materials.map((m) => [m.name, stated(m)]));
  for (const f of found) {
    const g = f.mesh.geometry, model = meshes[parser.associations.get(f.mesh)?.meshes]?.extras?.topology ?? null;
    f.key = `${g.uuid} ${looksOf(model).length ? model.faces.map(({ look }) => look ?? '') : ''}`; // the same shape with other looks is another part
    if (shapes.has(f.key)) continue;
    const line = f.edges?.geometry, p = numbers(line?.getAttribute('position'));
    const faces = numbers(g.getAttribute('_face')), ends = model && numbers(line?.getAttribute('_edge'));
    // A body without any line shows none, also when it has edges: those of a fine net of flat triangles are left out.
    const none = model && !line;
    const edgeOf = none ? [] : ends && Array.from({ length: (line.index?.count ?? ends.length) / 2 }, (_, i) => ends[line.index ? line.index.array[i * 2] : i * 2]);
    if (model) agree(model, faces, edgeOf, f.id);
    shapes.set(f.key, new Part(numbers(g.getAttribute('position')), g.index?.array ?? null, {
      normals: numbers(g.getAttribute('normal')),
      faces, edgeOf, model,
      layered: !!joined,
      lines: none ? new Float32Array(0) : line && (line.index ? Float32Array.from({ length: line.index.count * 3 }, (_, i) => p[line.index.array[(i / 3) | 0] * 3 + (i % 3)]) : p),
    }));
  }
  const parts = found.map(({ node, mesh, id, key, name, count }) => {
    const base = id || `part-${ids.size + 1}`;
    let unique = base;
    for (let n = 2; ids.has(unique); n++) unique = `${base}#${n}`;
    ids.add(unique);
    const given = materials[parser.associations.get(mesh.material)?.materials], part = shapes.get(key);
    return {
      id: unique, name: name ?? node.userData.name ?? unique, part, matrix: node.matrixWorld.clone(),
      material: given?.name ?? node.userData.material ?? null, meta: { ...node.userData, ...(count && { count }) }, visible: node.userData.visible !== false, designed: node.userData.opacity ?? 1,
      look: given ? stated(given) : {}, faceLooks: new Map(part.looks.filter((name) => looks.has(name)).map((name) => [name, looks.get(name)])),
    };
  });
  return { about: parser.json.asset.extras ?? null, parts };
}

/** The same file without the parts of its scene that `only` refuses. Their shapes stay in it, but the loader reads only what a part asks for. */
function fewer(data, only) {
  const size = new DataView(data).getUint32(12, true), json = JSON.parse(new TextDecoder().decode(new Uint8Array(data, 20, size))), scene = json.scenes[json.scene ?? 0];
  scene.nodes = scene.nodes.filter((i) => only(json.nodes[i].extras ?? {}));
  const text = new TextEncoder().encode(JSON.stringify(json)), long = Math.ceil(text.length / 4) * 4, out = new Uint8Array(data.byteLength - size + long), head = new DataView(out.buffer);
  out.set(new Uint8Array(data, 0, 20));
  head.setUint32(8, out.length, true);
  head.setUint32(12, long, true);
  out.fill(32, 20, 20 + long).set(text, 20);
  out.set(new Uint8Array(data, 20 + size), 20 + long);
  return out.buffer;
}

/** The numbers of an attribute one after the other, or undefined without one. Only when they lie otherwise they are copied. */
function numbers(a) {
  if (!a) return undefined;
  if (!a.isInterleavedBufferAttribute && a.array instanceof Float32Array) return a.array;
  const all = new Float32Array(a.count * a.itemSize);
  for (let i = 0; i < all.length; i++) all[i] = a.getComponent((i / a.itemSize) | 0, i % a.itemSize);
  return all;
}

/** What a material of the file says about a look, and only that; the rest is that of the default appearance. */
function stated({ pbrMetallicRoughness: { baseColorFactor: colour, roughnessFactor: roughness, metallicFactor: metalness } = {}, extensions }) {
  const transmission = extensions?.KHR_materials_transmission?.transmissionFactor;
  return {
    ...(colour && { color: `#${new THREE.Color(...colour.slice(0, 3)).getHexString()}`, opacity: colour[3] }), ...(roughness !== undefined && { roughness }),
    ...(metalness !== undefined && { metalness }), ...(transmission && { transmission }),
  };
}

/** Measurements are in mm of the part, so a placement that changes sizes is refused. */
export function sizeKept(matrix, id) {
  const [x, y, z] = [0, 1, 2].map((i) => new V3().setFromMatrixColumn(matrix, i));
  const off = [x.length() - 1, y.length() - 1, z.length() - 1, x.dot(y), y.dot(z), z.dot(x)];
  if (!off.every((v) => Math.abs(v) < 1e-4)) throw new Error(`The matrix of ${id} scales or shears the part. Only turning, moving and mirroring is possible.`);
}

/** The loader follows every address in a file. A scene brings its data along, so any address is refused. */
function ownDataOnly(data, url) {
  const head = new DataView(data);
  if (data.byteLength < 20 || head.getUint32(0, true) !== 0x46546c67) throw new Error(`${url} is not a GLB file.`);
  const { buffers = [], images = [] } = JSON.parse(new TextDecoder().decode(new Uint8Array(data, 20, head.getUint32(12, true))));
  if ([...buffers, ...images].some(({ uri }) => uri !== undefined && !/^data:/i.test(uri))) throw new Error(`${url} refers to other files. Only a scene in one file is loaded.`);
}
