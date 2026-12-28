// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The faces and edges that a scene names: which triangles and lines
// show them, and what the scene says about them, in coordinates of the document.
import * as THREE from '../vendor/three/build/three.module.js';
import { segmentQuads } from './part.js';

const V3 = THREE.Vector3;

/** The numbers in a mesh must be places in the lists of its topology; else a pick would show the values of another face. */
export function agree({ faces, edges }, ofVertices, ofSegments, id) {
  const wrong = (numbers, list) => numbers.some((n) => !Number.isInteger(n) || !list[n]);
  if (!ofVertices || wrong(ofVertices, faces)) throw new Error(`The faces in the mesh of ${id} are not those of its topology.`);
  if (edges.length && !ofSegments || wrong(ofSegments ?? [], edges)) throw new Error(`The edges in the mesh of ${id} are not those of its topology.`);
}

/**
 * The entry of a face or an edge with `basis` and `withinMm`, at the place of the part; null when the scene names none.
 * Points take the whole matrix, directions only its turn, also when it mirrors: a normal still points outwards.
 */
export function entry({ model }, kind, number, matrix) {
  const found = (kind === 'face' ? model?.faces : model?.edges)?.[number];
  if (!found) return null;
  const turn = new THREE.Matrix3().setFromMatrix4(matrix);
  const point = (p) => new V3(...p).applyMatrix4(matrix).toArray(), way = (d) => new V3(...d).applyMatrix3(turn).toArray();
  const { normal, origin, center, apex, axis } = found;
  return {
    ...structuredClone(found),
    ...(normal && { normal: way(normal) }), ...(origin && { origin: point(origin) }), ...(center && { center: point(center) }), ...(apex && { apex: point(apex) }),
    ...(axis && { axis: { origin: point(axis.origin), direction: way(axis.direction) } }),
    basis: model.basis, withinMm: model.withinMm,
  };
}

/** The triangles of one face, or the lines of one edge, as a geometry of their own. It lives as long as the part. */
export function shape(part, kind, number) {
  const key = `${kind} ${number}`;
  if (part.shapes.has(key)) return part.shapes.get(key);
  let g;
  if (kind === 'face') {
    const all = part.geometry.index.array, index = [];
    part.faces.forEach((f, t) => { if (f === number) index.push(all[t * 3], all[t * 3 + 1], all[t * 3 + 2]); });
    g = new THREE.BufferGeometry().setAttribute('position', part.geometry.getAttribute('position')).setIndex(index);
  } else {
    const ends = lines(part, number), data = new Float32Array(ends.length * 2);
    for (let i = 0; i < ends.length; i += 6) data.set(ends.slice(i, i + 6), i * 2);
    g = segmentQuads(data, ends.length / 6);
  }
  g.boundingSphere = part.geometry.boundingSphere;
  part.shapes.set(key, g);
  return g;
}

/** The lines of an edge in the mesh: 6 numbers each. */
export function lines(part, edge) {
  const { segments } = part.lines.userData, out = [];
  part.edgeOf.forEach((e, i) => { if (e === edge) out.push(...segments.subarray(i * 12, i * 12 + 6)); });
  return out;
}

/** The corners of a part: the ends of its edges. A point of a line that goes on belongs to two lines of the edge. */
export function corners(part) {
  if (part.corners) return part.corners;
  const { segments } = part.lines.userData, ends = new Map(), found = new Map();
  part.edgeOf.forEach((edge, i) => {
    for (const k of [0, 3]) {
      const p = [...segments.subarray(i * 12 + k, i * 12 + k + 3)], at = p.map((v) => Math.round(v * 1e4)).join(), key = `${edge} ${at}`;
      if (!ends.delete(key)) ends.set(key, [at, p]);
    }
  });
  for (const [at, p] of ends.values()) found.set(at, p);
  return part.corners = [...found.values()];
}

/** How far a face reaches along an axis, from the origin of the axis, in the mesh. For drawing the axis. */
export function reach(part, face, { origin, direction }) {
  const { index, attributes: { position } } = shape(part, 'face', face), p = new V3(), o = new V3(...origin), d = new V3(...direction);
  let low = Infinity, high = -Infinity;
  for (const i of index.array) {
    const at = p.fromBufferAttribute(position, i).sub(o).dot(d);
    low = Math.min(low, at);
    high = Math.max(high, at);
  }
  return [low, high];
}

// ---------- words ----------

/** How far a value that is read from the surface itself can be off, in mm: files round to it. */
const ROUNDED = 0.000001;
/** Where one value of a face or an edge comes from: `exact` of the entry names those that are better than the rest. */
export const sure = ({ exact, basis, withinMm }, name) => (exact?.includes(name) ? { basis: 'exact', withinMm: ROUNDED } : { basis, withinMm });

/** A number as sure as it is: three decimals, or two when it can be more than half a thousandth off. */
export const size = (v, { withinMm }) => { const n = v.toFixed(withinMm <= 0.0005 ? 3 : 2); return Number(n) === 0 ? n.replace('-', '') : n; };
/** Where a value comes from, when it is not exact. */
export const source = ({ basis, withinMm }) => (basis === 'exact' ? [] : [`from ${basis === 'surface' ? 'surfaces' : 'facets'}, within ${Number(withinMm.toPrecision(2))} mm`]);

const EDGES = {
  line: () => 'straight edge', circle: (_, n) => `circle, R ${n('radius')}`, arc: () => 'arc', ellipse: ({ radii }, n) => `ellipse, R ${n('radii', radii[0])} and ${n('radii', radii[1])}`,
  spline: () => 'curved edge', curve: () => 'curved edge',
};

const NAMES = { radius: 'radius', tubeRadius: 'radius of the ring', height: 'height', area: 'area', halfAngleDeg: 'angle', axis: 'axis', center: 'centre', length: 'length', radii: 'radii' };

/** What a pick shows: the main value, and the others in lines under it. The last line says which of them are not exact. */
export function words(info) {
  const { kind, radius } = info, loose = new Set(), out = [];
  const of = (name) => { const known = sure(info, name); if (known.basis !== 'exact') loose.add(NAMES[name]); return known; };
  const n = (name, v = info[name]) => size(v, of(name)), about = (name) => (of(name).basis === 'exact' ? '' : '≈ ');
  let main;
  if (info.area === undefined) {
    if (kind === 'circle') main = `${about('radius')}Ø ${n('radius', radius * 2)} mm`; else if (kind === 'arc') main = `${about('radius')}R ${n('radius')} mm`; else main = `${about('length')}${n('length')} mm`;
    out.push(EDGES[kind](info, n));
    if (radius) out.push(`length ${n('length')}`, `centre ${info.center.map((v) => n('center', v)).join(' ')}`);
    out.push(info.angleDeg === null ? 'open border' : `${info.angleDeg.toFixed(1)}° between its faces${info.angleDeg < 0.05 ? ', smooth' : ''}`);
  } else {
    const inner = info.convex === false ? 'inner ' : '', way = info.normal ?? info.axis?.direction;
    if (kind === 'cylinder' || kind === 'sphere') { main = `${about('radius')}Ø ${n('radius', radius * 2)} mm`; out.push(`${inner}${kind === 'sphere' ? 'ball' : kind}, R ${n('radius')}`); }
    else if (kind === 'cone') {
      main = `${about('halfAngleDeg')}${(info.halfAngleDeg * 2).toFixed(1)}°`;
      out.push(`${inner}cone, half angle ${info.halfAngleDeg.toFixed(1)}°`, `R ${n('radius')} at ${info.axis.origin.map((v) => n('radius', v)).join(' ')}`);
    } else if (kind === 'torus') { main = `${about('tubeRadius')}R ${n('tubeRadius')} mm`; out.push(`${inner}ring, middle R ${n('radius')}`); }
    else main = kind === 'plane' ? 'Flat face' : 'Free face';
    if (info.height) out.push(`height ${n('height')}`);
    out.push(`area ${n('area')} mm²`);
    if (kind === 'sphere') out.push(`centre ${info.center.map((v) => n('center', v)).join(' ')}`);
    if (way) out.push(`${info.normal ? 'faces' : 'axis'} ${named(way, !info.normal)}${info.axis ? through(info.axis, (v) => n('axis', v)) : ''}`);
  }
  const [from] = source(info);
  return [main, ...out, ...(from && loose.size ? [info.exact ? `${[...loose].join(', ')} ${from}` : from] : [])];
}

/** A direction by the axis it runs along, or by its three numbers. Of an axis the sign says nothing. */
function named(way, both) {
  const k = way.findIndex((v) => Math.abs(v) > 1 - 1e-9);
  return k < 0 ? way.map((v) => (Math.abs(v) < 5e-4 ? 0 : v).toFixed(3)).join(' ') : `${both ? '' : way[k] < 0 ? '−' : '+'}${'XYZ'[k]}`;
}

/** Where an axis along X, Y or Z runs: its other two coordinates. */
function through({ origin, direction }, n) {
  const k = direction.findIndex((v) => Math.abs(v) > 1 - 1e-9);
  return k < 0 ? '' : ` at ${[0, 1, 2].filter((i) => i !== k).map((i) => `${'XYZ'[i]} ${n(origin[i])}`).join(' ')}`;
}
