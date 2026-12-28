// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// Measuring distance, angle and radius, and the dimension lines over the picture.
//
// Of one face or edge the scene knows the values (topology.js); the values between two are asked of the program, with
// the function that the page hands to the viewer. Without the one or the other the display mesh is measured, and
// that is written beside it. The value always is that of the assembled parts, also while they are drawn apart (explode).
import * as THREE from '../vendor/three/build/three.module.js';
import { outline } from './outline.js';
import { el } from './dom.js';
import { corners, entry, lines, reach, size, source, sure, words } from './topology.js';

const V3 = THREE.Vector3;
const TOOLS = ['select', 'select-face', 'select-edge', 'measure-distance', 'measure-angle', 'measure-radius'];
const BLOCK = 32; // lines or corners in one box
const MESH = 'from the mesh'; // under a value that the program did not give
const TO_CORNER = 10, TO_EDGE = 7; // pixels
const BIG = '600 13px "Segoe UI", system-ui, sans-serif', LITTLE = '11px "Segoe UI", system-ui, sans-serif';
const BESIDE = 260, NEAR = 60; // pixels a dimension line goes from its points to stand beside the model; else it stays near
const CENTRE = [11, 4, 2, 4]; // the dashes of an axis
const NAMES = { distance: 'smallest distance', 'centre-distance': 'between the centres', angle: 'angle', radius: 'radius', length: 'length', area: 'area', volume: 'volume' };
const mm = (v) => `${v.toFixed(2)} mm`;

export class Measure {
  constructor(viewer, host) {
    this.viewer = viewer;
    this.canvas = el('canvas', 'v3d-overlay', host);
    this.tool = 'select';
    this.first = null; // the first of two picks
    this.spot = null;  // what a click would pick now
    this.asked = null; // the two picks whose values the program is asked for
    this.note = null;  // the face or edge that was selected, with its values
    this.hint = null;  // { object, point, text }: why nothing was selected or measured
    this.list = [];
  }

  get active() { return this.tool.startsWith('measure'); }

  setTool(tool) {
    if (!TOOLS.includes(tool)) throw new Error(`Unknown tool: ${tool}`);
    this.tool = tool;
    this.cancel();
  }

  /** Forget what is not finished. An answer that comes later is not used. */
  cancel() { this.first = this.spot = this.asked = this.note = this.hint = null; }

  clear() { this.list = []; this.cancel(); }

  /** The faces and edges that a measurement in progress has taken. */
  taken() { return [this.first, ...(this.asked ?? [])].map((p) => p?.named).filter((p) => p?.kind); }

  /** Forget everything that was measured on a part. */
  drop(object) {
    this.list = this.list.filter((m) => !m.objects.includes(object));
    for (const key of ['first', 'spot', 'note', 'hint']) if (this[key]?.object === object) this[key] = null;
    if (this.asked?.some((p) => p.object === object)) this.asked = null;
  }

  /** A part was put at another place: what was measured there is forgotten, the values of a selected face go with it. */
  moved(object, by) {
    this.list = this.list.filter((m) => !m.objects.includes(object));
    for (const key of ['first', 'spot', 'hint']) if (this[key]?.object === object) this[key] = null;
    if (this.asked?.some((p) => p.object === object)) this.asked = null;
    const { note } = this;
    if (note?.object === object) this.note = { ...note, point: note.point.clone().applyMatrix4(by), info: entry(object.part, note.kind, note.number, object.matrix) };
  }

  // ---------- picking ----------

  /** Show what is under the cursor. */
  move(x, y) { this.spot = this._take(x, y); }

  /** The pick on the display mesh, and in `named` the corner, edge or face of the scene when the program can be asked. */
  _take(x, y) {
    if (this.tool === 'measure-radius') return this._round(x, y);
    const named = this.viewer.program && this.named(x, y, this.tool === 'measure-distance' ? ['corner', 'edge', 'face'] : ['edge', 'face']), mesh = this._snap(x, y);
    if (!named?.kind) return mesh;
    return { ...(mesh?.object === named.object && mesh), object: named.object, named };
  }

  click(x, y) {
    const pick = this._take(x, y);
    this.hint = this.asked = null;
    if (!pick) return;
    if (this.tool === 'measure-radius') return this._finish(pick.done ?? radius(pick));
    if (!this.first) { this.first = pick; return; }
    const { first } = this;
    if (askable(first, pick)) {
      if (JSON.stringify(asPick(first.named)) === JSON.stringify(asPick(pick.named))) return; // twice the same
      this.first = null;
      return this._ask(first, pick);
    }
    if (!first.kind || !pick.kind) { this.hint = { object: pick.object, point: pick.point ?? pick.named.point, text: 'Not measured', small: ['Of one part only the display mesh can be measured.', 'Pick the place on the other part again.'] }; return; }
    const done = this.tool === 'measure-distance' ? distance(first, pick) : angle(first, pick);
    if (!done) return; // twice the same
    this.first = null;
    this._finish(done);
  }

  /** Ask the program for the values between two picks, and show them when they come. */
  async _ask(a, b) {
    const { viewer, tool } = this, asked = this.asked = [a, b];
    setTimeout(() => { asked.slow = true; if (this.asked === asked) viewer._invalidate(); }, 250);
    // The program knows the places of the scene: a posed part is asked for there, and the answer is taken to where it is.
    const picks = [a, b].map(({ named }) => asPick({ ...named, point: named.point.clone().applyMatrix4(posed(named.object).invert()) }));
    let values, failed;
    try {
      ({ values } = await viewer.program({ a: picks[0], b: picks[1] }));
      if (!values?.length) throw new Error('The program gave no value.');
      values = values.map((v) => ({ ...v, points: v.points.map((p) => new V3(...p).applyMatrix4(posed(a.object)).toArray()) }));
    } catch (e) { failed = e; }
    if (this.asked !== asked) return; // another pick was made, or a part is gone
    this.asked = null;
    viewer._invalidate();
    if (failed) { this.hint = { object: b.object, point: b.named.point, text: 'Not measured', small: [failed.message] }; return; }
    // The tool for angles shows the angle first.
    if (tool === 'measure-angle') values = [...values].sort((p, q) => (q.kind === 'angle') - (p.kind === 'angle'));
    const { kind, value, unit, points, basis, withinMm } = values[0], drawn = a.kind && b.kind && kind === 'angle' ? angle(a, b) : null;
    this._finish({
      kind, value, unit, points: points.map((p) => new V3(...p)), objects: [a.object, b.object], values, basis, withinMm, at: [a.named.point, b.named.point],
      arc: drawn?.corner && Math.abs(drawn.value - value) < 0.5 ? drawn : null, more: { picks },
    });
  }

  _finish(m) {
    this.list.push(m);
    const { kind, value, unit, objects, more, basis = 'display mesh', withinMm = null } = m, points = m.points.map((p) => p.toArray());
    this.viewer._emit('measure', { kind, value, unit, points, ids: objects.map((o) => o.id), ...more, basis, withinMm, values: m.values ?? [{ kind, value, unit, basis, withinMm, points }] });
  }

  /**
   * The corner, edge or face under the cursor that the scene names, the first of the `wanted` that is there; `round`
   * are the edges with a radius. Its point is that of the assembled part. Without a `kind`: the scene names no faces
   * and edges of this part. Null where there is none.
   * @returns {{ object, kind?: 'corner' | 'edge' | 'face', number?: number, point: THREE.Vector3, normal?: THREE.Vector3 } | null}
   */
  named(clientX, clientY, wanted) {
    const v = this.viewer, r = v.surface.getBoundingClientRect(), x = clientX - r.left, y = clientY - r.top, ray = v.picker.ray(clientX, clientY), found = [];
    const edge = wanted.includes('edge'), round = wanted.includes('round');
    for (const o of edge || round || wanted.includes('corner') ? v.picker.near(ray, TO_CORNER) : []) {
      const { model, edgeOf, lines: { userData: { segments } } } = o.part;
      if (!model) continue;
      const show = this._projector(new THREE.Matrix4().makeTranslation(o.offset).multiply(o.matrix));
      if (wanted.includes('corner')) {
        for (const p of corners(o.part)) {
          const q = show(...p), away = q ? Math.hypot(q[0] - x, q[1] - y) : Infinity;
          if (away < TO_CORNER) found.push({ rank: 0, away, object: o, kind: 'corner', at: p });
        }
      }
      if (!edge && !round) continue;
      const lines = o.part.blocks ??= blocks(edgeOf.length, (i) => [segments.subarray(i * 12, i * 12 + 3), segments.subarray(i * 12 + 3, i * 12 + 6)]);
      for (const i of this._around(o, ray, TO_EDGE, lines)) {
        if (!edge && !model.edges[edgeOf[i]].radius) continue;
        const k = i * 12, a = show(segments[k], segments[k + 1], segments[k + 2]), b = a && show(segments[k + 3], segments[k + 4], segments[k + 5]);
        if (!b) continue;
        const { away, along } = nearest(a, b, x, y);
        if (away < TO_EDGE) found.push({ rank: 1, away, object: o, kind: 'edge', number: edgeOf[i], at: [0, 1, 2].map((c) => segments[k + c] + (segments[k + 3 + c] - segments[k + c]) * along) });
      }
    }
    found.sort((a, b) => a.rank - b.rank || a.away - b.away);
    for (const { object, kind, number, at } of found.slice(0, 24)) {
      const point = new V3(...at).applyMatrix4(object.matrix);
      if (v.picker.seen(point.clone().add(object.offset))) return { object, kind, number, point };
    }
    const hit = v.picker.cast(ray);
    if (!hit) return null;
    const { object, normal } = hit, place = { object, point: hit.point.clone().sub(object.offset), normal };
    if (!object.part.model) return { ...place, small: ['The scene does not name the faces', 'and edges of this part.'], text: 'No values' };
    return wanted.includes('face') && hit.face !== null ? { ...place, kind: 'face', number: hit.face } : null;
  }

  /** The radius under the cursor: of a circle or an arc, of a round face, or of the nearest circle at the rim of another face. */
  _round(x, y) {
    const named = this.named(x, y, ['round', 'face']);
    if (!named?.kind) { const mesh = this._snap(x, y); return mesh?.object.part.model ? null : mesh; } // what the scene names is not measured on the mesh
    const { object, point } = named, { part, matrix } = object;
    let { kind, number } = named, info = entry(part, kind, number, matrix);
    if (kind === 'face' && !['cylinder', 'sphere', 'torus'].includes(info.kind)) {
      let least = Infinity;
      for (const { id, radius: r } of part.model.edges.filter((e) => e.radius && e.faces.includes(number))) {
        const c = entry(part, 'edge', id, matrix), d = point.clone().sub(new V3(...c.center)), high = d.dot(new V3(...c.normal)), away = Math.hypot(high, Math.sqrt(Math.max(0, d.lengthSq() - high * high)) - r);
        if (away < least) { least = away; [kind, number, info] = ['edge', id, c]; }
      }
      if (kind === 'face') return null;
    }
    const { basis, withinMm } = sure(info, info.tubeRadius === undefined ? 'radius' : 'tubeRadius'), normal = new V3(...(info.normal ?? info.axis?.direction ?? [0, 0, 1])), center = new V3(...(info.center ?? info.axis.origin));
    const d = point.clone().sub(center), flat = d.clone().addScaledVector(normal, -d.dot(normal)).normalize();
    if (info.kind === 'cylinder') center.addScaledVector(normal, d.dot(normal));
    if (info.kind === 'torus') center.addScaledVector(flat, info.radius);
    const value = info.tubeRadius ?? info.radius, rim = center.clone().addScaledVector(kind === 'edge' || info.kind === 'cylinder' ? flat : point.clone().sub(center).normalize(), value);
    const whole = info.kind === 'circle' || (info.kind === 'cylinder' && info.area > 0.98 * 2 * Math.PI * value * info.height);
    const path = whole ? turnAround(center, normal, flat, value) : info.kind === 'arc' ? inOrder(lines(part, number), center, normal, flat, matrix) : [];
    const circle = { center, normal, radius: value, path, closed: whole, approximate: basis !== 'exact' };
    const more = { diameter: value * 2, normal: normal.toArray(), approximate: circle.approximate, picks: [asPick({ object, kind, number })] };
    return { object, point, named: { object, kind, number, point }, circle, done: { kind: 'radius', value, unit: 'mm', points: [center, rim], objects: [object], circle, more, basis, withinMm } };
  }

  /**
   * The corner, edge, circle or face point under the cursor. Its points are those of the assembled part;
   * `object.offset` leads to where they are drawn. `approximate`: the edge or face is a piece of a curved
   * one in the mesh, so its direction and a point on it are only near those of the part.
   */
  _snap(clientX, clientY) {
    const v = this.viewer, r = v.surface.getBoundingClientRect(), x = clientX - r.left, y = clientY - r.top;
    const ray = v.picker.ray(clientX, clientY), hit = v.picker.cast(ray), round = this.tool === 'measure-radius', found = [];
    const offer = (rank, away, pick) => { if (away < (rank ? TO_EDGE : TO_CORNER)) found.push({ rank, away, ...pick }); };
    for (const o of v.picker.near(ray, TO_CORNER)) {
      const { points } = o.part.topology, shape = outline(o.part);
      const show = this._projector(new THREE.Matrix4().makeTranslation(o.offset).multiply(o.matrix)), at = (i) => show(points[i * 3], points[i * 3 + 1], points[i * 3 + 2]);
      const point = (i) => new V3(points[i * 3], points[i * 3 + 1], points[i * 3 + 2]).applyMatrix4(o.matrix);
      if (this.tool === 'measure-distance') {
        const corners = shape.cornerBlocks ??= blocks(shape.corners.length, (n) => [points.slice(shape.corners[n] * 3, shape.corners[n] * 3 + 3)]);
        for (const n of this._around(o, ray, TO_CORNER, corners)) {
          const i = shape.corners[n], p = at(i);
          if (p) offer(0, Math.hypot(p[0] - x, p[1] - y), { kind: 'vertex', object: o, point: () => point(i) });
        }
      }
      const edges = shape.edgeBlocks ??= blocks(shape.edges.length / 2, (n) => [0, 1].map((k) => points.slice(shape.edges[n * 2 + k] * 3, shape.edges[n * 2 + k] * 3 + 3)));
      for (const n of this._around(o, ray, TO_EDGE, edges)) {
        const i = n * 2;
        if (round && shape.circle[i / 2] < 0) continue;
        const a = at(shape.edges[i]), b = a && at(shape.edges[i + 1]);
        if (!b) continue;
        const near = nearest(a, b, x, y);
        offer(1, near.away, { kind: 'edge', object: o, ends: () => [point(shape.edges[i]), point(shape.edges[i + 1])], along: near.along, circle: shape.circle[i / 2], approximate: shape.circle[i / 2] >= 0 || !!shape.bent[i / 2] });
      }
      const cut = !round && v.cutter.outlines.get(o); // outline of the cut face, where it is drawn
      if (cut) {
        const show = this._projector(new THREE.Matrix4()), { line, from } = cut, { facet } = o.part;
        for (let i = 0; i < line.length; i += 6) {
          const a = show(line[i], line[i + 1], line[i + 2]), b = a && show(line[i + 3], line[i + 4], line[i + 5]);
          if (!b) continue;
          const near = nearest(a, b, x, y);
          offer(1, near.away, { kind: 'edge', object: o, ends: () => [0, 3].map((k) => new V3(line[i + k], line[i + 1 + k], line[i + 2 + k]).sub(o.offset)), along: near.along, circle: -1, approximate: !!facet[from[i / 2 + 2]] });
        }
      }
    }
    found.sort((a, b) => a.rank - b.rank || a.away - b.away);
    for (const f of found.slice(0, 24)) {
      const ends = f.ends?.(), point = ends ? ends[0].clone().lerp(ends[1], f.along) : f.point();
      if (!v.picker.seen(point.clone().add(f.object.offset))) continue;
      const pick = { kind: f.kind, object: f.object, point, approximate: f.approximate };
      if (ends) Object.assign(pick, { ends, direction: ends[1].clone().sub(ends[0]).normalize() });
      if (round) pick.circle = this._circle(f.object, f.circle);
      return pick;
    }
    if (!hit) return null;
    const pick = { kind: 'face', object: hit.object, point: hit.point.clone().sub(hit.object.offset), normal: hit.normal, approximate: !!hit.object.part.facet[hit.triangle] };
    if (!round) return pick;
    let least = Infinity;
    for (const i of outline(hit.object.part).faces.get(hit.face) ?? []) { // the circle at the rim of this face that is nearest
      const c = this._circle(hit.object, i), d = pick.point.clone().sub(c.center), high = d.dot(c.normal);
      const away = Math.hypot(high, Math.sqrt(Math.max(0, d.lengthSq() - high * high)) - c.radius);
      if (away < least) { least = away; pick.circle = c; }
    }
    return pick.circle ? pick : null;
  }

  /** The numbers of the lines or corners of a part that can be less than some pixels from the ray; `list`: the boxes around blocks of them. */
  *_around(o, ray, pixels, list) {
    const line = ray.clone().applyMatrix4(o.inverse), { min, max } = o.box, box = new THREE.Box3(); // the ray as the part sees it
    const reach = pixels * Math.max(...[min.x, max.x].flatMap((x) => [min.y, max.y].flatMap((y) => [min.z, max.z].map((z) => this.viewer.navigation.pixelAt(new V3(x, y, z)))))); // mm, at its far end
    for (const { from, to, around } of list) if (line.intersectsBox(box.copy(around).expandByScalar(reach))) for (let i = from; i < to; i++) yield i;
  }

  _circle(object, i) {
    const c = outline(object.part).circles[i], place = (p) => p.clone().applyMatrix4(object.matrix);
    return { center: place(c.center), normal: c.normal.clone().transformDirection(object.matrix), radius: c.radius, path: c.path.map(place), closed: c.closed, approximate: c.approximate };
  }

  /** From coordinates behind `matrix` to pixels and depth; null behind the viewer or cut away. */
  _projector(matrix) {
    const { camera, width, height } = { camera: this.viewer.navigation.camera, width: this.viewer.stage.width, height: this.viewer.stage.height };
    const e = new THREE.Matrix4().multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse).multiply(matrix).elements;
    const m = matrix.elements, plane = this.viewer.plane, n = plane?.normal;
    return (x, y, z) => {
      const w = e[3] * x + e[7] * y + e[11] * z + e[15];
      if (w <= 0) return null;
      if (plane && n.x * (m[0] * x + m[4] * y + m[8] * z + m[12]) + n.y * (m[1] * x + m[5] * y + m[9] * z + m[13]) + n.z * (m[2] * x + m[6] * y + m[10] * z + m[14]) + plane.constant < -0.01) return null;
      return [((e[0] * x + e[4] * y + e[8] * z + e[12]) / w + 1) * width / 2, (1 - (e[1] * x + e[5] * y + e[9] * z + e[13]) / w) * height / 2, w];
    };
  }

  // ---------- drawing ----------

  /** Draw the dimension lines on the canvas over the picture. */
  update() {
    const { stage } = this.viewer, w = Math.floor(stage.width * stage.ratio), h = Math.floor(stage.height * stage.ratio), { canvas } = this;
    if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; this.drawn = false; }
    const { regions, comparing, display, corner } = this.viewer, legend = comparing && display.legend, something = !!(this.list.length || this.first || this.spot || this.note || this.hint || this.asked || regions.length || legend);
    if (!this.drawn && !something) return;
    const ctx = canvas.getContext('2d');
    ctx.setTransform(stage.ratio, 0, 0, stage.ratio, 0, 0);
    ctx.clearRect(0, 0, stage.width, stage.height);
    this.drawn = something;
    const { first, spot, asked } = this, waits = first?.named && (!spot || askable(first, spot)); // for the program, which tells the value
    this.draw(ctx, first?.kind && spot?.kind && !waits && this.tool === 'measure-distance' ? distance(first, spot) : null);
    for (const pick of [first, spot, ...(asked ?? [])]) if (pick) this._mark(ctx, pick);
    if (legend) corner.legend(ctx);
  }

  /** The finished measurements, and the one that a second click would finish, in pixels of the picture. */
  draw(ctx, next = null) {
    const list = next ? [...this.list, next] : this.list;
    this.plates = []; // where the labels of this picture stand
    for (const m of list) if (m.objects.every((o) => this.viewer._shown(o))) this[`_${m.values ? 'values' : m.kind}`](ctx, m);
    if (this.note && this.viewer._shown(this.note.object)) this._note(ctx, this.note);
    if (this.asked?.slow) this._label(ctx, this._beyond(this.asked[1].named), 'Measuring …');
    if (this.hint) this._label(ctx, this._beyond(this.hint), this.hint.text, this.hint.small);
    for (const region of this.viewer.regions) this._region(ctx, region);
    this._write(ctx);
  }

  /** The label of a marked region, beside it. */
  _region(ctx, { id, place, size, label }) {
    const object = this.viewer.objects.get(id);
    if (!label || !object || !this.viewer._shown(object)) return;
    const seen = (x, y, z) => this._at(new V3(x, y, z).multiply(size).applyMatrix4(place).applyMatrix4(posed(object)).add(object.offset));
    const from = seen(0, 0, 0), middle = this._at(object.box.getCenter(new V3())), corners = [-0.5, 0.5].flatMap((x) => [-0.5, 0.5].flatMap((y) => [-0.5, 0.5].map((z) => seen(x, y, z))));
    if (!from || !middle || corners.includes(null)) return;
    let way = [from[0] - middle[0], from[1] - middle[1]];
    const l = Math.hypot(...way);
    way = l < 8 ? [0, -1] : way.map((v) => v / l); // away from the middle of the part, or up when it is there
    const far = Math.max(...corners.map((c) => (c[0] - from[0]) * way[0] + (c[1] - from[1]) * way[1])) + 18;
    this._label(ctx, [from[0] + way[0] * far, from[1] + way[1] * far], label, [], way, 0, 0, from);
  }

  _at(point) {
    const { camera, height, width } = { camera: this.viewer.navigation.camera, width: this.viewer.stage.width, height: this.viewer.stage.height };
    const p = new THREE.Vector4(point.x, point.y, point.z, 1).applyMatrix4(camera.matrixWorldInverse).applyMatrix4(camera.projectionMatrix);
    return p.w > 0 ? [(p.x / p.w + 1) * width / 2, (1 - p.y / p.w) * height / 2] : null;
  }

  /** A line through points of the scene. */
  _line(ctx, points, look) {
    const p = points.map((q) => this._at(q));
    if (p.length > 1 && p.every((q) => q)) this._stroke(ctx, p, look);
  }

  /** A line through points of the picture, with a light seam so that it is seen on every part. */
  _stroke(ctx, p, { width = 1.4, arrows = 0, color, dash = [] } = {}) {
    const { line, paper } = this.viewer.stage.theme;
    const path = new Path2D();
    p.forEach(([x, y], i) => (i ? path.lineTo(x, y) : path.moveTo(x, y)));
    const head = (from, to) => {
      const l = Math.hypot(to[0] - from[0], to[1] - from[1]);
      if (l < 22) return;
      const x = (to[0] - from[0]) / l, y = (to[1] - from[1]) / l;
      path.moveTo(to[0] - x * 9 - y * 3.4, to[1] - y * 9 + x * 3.4);
      path.lineTo(to[0], to[1]);
      path.lineTo(to[0] - x * 9 + y * 3.4, to[1] - y * 9 - x * 3.4);
    };
    if (arrows > 1) head(p[1], p[0]);
    if (arrows) head(p.at(-2), p.at(-1));
    ctx.lineCap = ctx.lineJoin = 'round';
    ctx.strokeStyle = paper;
    ctx.globalAlpha = 0.75;
    ctx.lineWidth = width + 2.4;
    ctx.stroke(path);
    ctx.globalAlpha = 1;
    ctx.strokeStyle = color ?? line;
    ctx.lineWidth = width;
    ctx.setLineDash(dash);
    ctx.stroke(path);
    ctx.setLineDash([]);
  }

  _dot(ctx, point) {
    const p = this._at(point), { line, paper } = this.viewer.stage.theme;
    if (!p) return;
    ctx.beginPath();
    ctx.arc(p[0], p[1], 3.2, 0, 7);
    ctx.fillStyle = line;
    ctx.strokeStyle = paper;
    ctx.lineWidth = 1.5;
    ctx.fill();
    ctx.stroke();
  }

  /**
   * A value with smaller lines under it, whole inside the picture. With `out`, a direction in the picture,
   * it stands on that side of `at`. A line across `out` that is long enough (`room`) carries it, and it
   * covers no more than `back` pixels on the other side; where the picture has so little room
   * that it would cover them, it stands beyond them. A leader runs to it from `rim`.
   */
  _label(ctx, at, text, small = [], out = null, room = 0, back = 0, rim = null) {
    if (!at) return;
    const { stage: { width, height }, toolbar } = this.viewer, bottom = height - (toolbar?.height ?? 0);
    ctx.font = BIG;
    let w = ctx.measureText(text).width, [x, y] = at;
    ctx.font = LITTLE;
    for (const s of small) w = Math.max(w, ctx.measureText(s).width);
    w += 16;
    const h = 23 + small.length * 15, within = ([x, y]) => [Math.max(4, Math.min(width - w - 4, x - w / 2)) + w / 2, Math.max(4, Math.min(bottom - h - 4, y - h / 2)) + h / 2];
    if (out) {
      const half = (Math.abs(out[0]) * w + Math.abs(out[1]) * h) / 2 + 5, carried = Math.abs(out[1]) * w + Math.abs(out[0]) * h < room - 48;
      const put = (by) => within([at[0] + out[0] * by, at[1] + out[1] * by]);
      [x, y] = put(carried ? Math.max(0, half - back) : half);
      if (back && (x - at[0]) * out[0] + (y - at[1]) * out[1] + back < half - 1) [x, y] = put(-back - half);
    }
    [x, y] = within([x, y]);
    x = Math.round(x - w / 2);
    y = Math.round(y - h / 2);
    // Labels do not cover each other: the nearest free place above or below, where the picture has one.
    const beside = this.plates.filter((p) => x < p.x + p.w + 3 && p.x < x + w + 3), free = (at) => beside.every((p) => at >= p.y + p.h + 3 || p.y >= at + h + 3);
    y = [y, ...beside.flatMap((p) => [p.y - h - 3, p.y + p.h + 3])].filter((at) => at >= 4 && at <= bottom - h - 4 && free(at)).sort((a, b) => Math.abs(a - y) - Math.abs(b - y))[0] ?? y;
    this.plates.push({ x, y, w, h, text, small });
    if (rim) this._stroke(ctx, [rim, [x + w / 2, y + h / 2]], { width: 1.1 });
  }

  /** The labels over all lines, so that none runs through a text. */
  _write(ctx) {
    for (const { x, y, w, h, text, small } of this.plates) {
      this._plate(ctx, x, y, w, h);
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.font = BIG;
      ctx.fillText(text, x + w / 2, y + 12);
      ctx.font = LITTLE;
      small.forEach((s, i) => ctx.fillText(s, x + w / 2, y + 27 + i * 15));
    }
  }

  /** The light ground of a text. Leaves the colour set for the text. */
  _plate(ctx, x, y, w, h) {
    const { line, paper } = this.viewer.stage.theme;
    ctx.beginPath();
    ctx.roundRect(x, y, w, h, 5);
    ctx.globalAlpha = 0.94;
    ctx.fillStyle = paper;
    ctx.fill();
    ctx.globalAlpha = 0.35;
    ctx.strokeStyle = line;
    ctx.lineWidth = 1;
    ctx.stroke();
    ctx.globalAlpha = 1;
    ctx.fillStyle = line;
  }

  /** While the parts are drawn apart, the value between two of them is not that of the line. */
  _apart(m) { return this.viewer.explode > 0 && m.objects[0] !== m.objects.at(-1) ? ' (assembled)' : ''; }

  /** Points of the assembled parts, the first on the first part, where they are drawn. */
  _drawn(m, points) { return points.map((p, i) => new V3(...p).add(m.objects.at(i ? -1 : 0).offset)); }

  /** A place in the picture beside a pick, away from the middle of its part. */
  _beyond({ object, point }, far = 0) {
    const p = this._at(point.clone().add(object.offset)), c = this._at(object.box.getCenter(new V3()));
    if (!p || !c) return null;
    const l = Math.hypot(p[0] - c[0], p[1] - c[1]) || 1;
    return far ? [p[0] + (p[0] - c[0]) / l * far, p[1] + (p[1] - c[1]) / l * far] : p;
  }

  /** The selected face or edge: its axis or centre, and what the scene says about it. */
  _note(ctx, { object, kind, number, point, info }) {
    const by = object.offset, at = (p) => new V3(...p).add(by), { axis, center } = info;
    if (axis) {
      const d = new V3(...axis.direction), [low, high] = reach(object.part, number, object.part.model.faces[number].axis), more = (high - low) * 0.12 + this.viewer.navigation.pixelAt(at(axis.origin)) * 14;
      this._line(ctx, [low - more, high + more].map((t) => at(axis.origin).addScaledVector(d, t)), { width: 1.1, dash: CENTRE });
    }
    if (center) this._dot(ctx, at(center));
    if (center && kind === 'edge') this._line(ctx, [at(center), at(point)], { width: 1.1, arrows: 1 });
    const from = this._beyond({ object, point }), to = this._beyond({ object, point }, 40), [text, ...small] = words(info);
    if (from) this._label(ctx, to, text, small, [(to[0] - from[0]) / 40, (to[1] - from[1]) / 40], 0, 0, from);
  }

  /** What the program said about two picks: the smallest distance and that of the centres with their lines, the rest as text. */
  _values(ctx, m) {
    const [first, ...rest] = m.values, of = (kind) => m.values.find((v) => v.kind === kind && v.points.length === 2), centres = of('centre-distance'), gap = of('distance');
    const loose = m.values.filter((v) => v.basis !== 'exact' && v.withinMm !== null).sort((a, b) => b.withinMm - a.withinMm)[0];
    const said = (v) => `${v.basis === 'exact' ? '' : '≈ '}${v.unit === 'deg' ? `${v.value.toFixed(1)}°` : `${size(v.value, v)} ${v.unit.replace('2', '²').replace('3', '³')}`}`;
    const text = `${said(first)}${this._apart(m)}`, small = [NAMES[first.kind], ...rest.map((v) => `${NAMES[v.kind]} ${said(v)}`), ...(loose ? source(loose) : [])];
    if (centres) {
      const ends = this._drawn(m, centres.points);
      this._line(ctx, ends, { width: 1.1, dash: CENTRE });
      for (const p of ends) this._dot(ctx, p);
    }
    if (m.arc) return this._angle(ctx, { ...m.arc, text, small });
    if (first === gap && first.value > 1e-6) return this._dimension(ctx, this._drawn(m, gap.points), text, small);
    const ends = this._drawn(m, m.at), [a, b] = ends.map((p) => this._at(p));
    this._line(ctx, ends, { dash: [4, 4] });
    if (a && b) this._label(ctx, [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2], text, small);
  }

  _distance(ctx, m) {
    const parts = ['X', 'Y', 'Z'].map((n, i) => `Δ${n} ${Math.abs(m.more.delta[i]).toFixed(2)}`);
    const free = m.more.picks.map((k, i) => (m.curved[i] ? `curved ${k}` : k)).filter((k) => k !== 'vertex'), one = (k) => `${k === 'edge' ? 'an' : 'a'} ${k}`;
    const small = m.more.delta.filter((d) => Math.abs(d) > 0.005).length < 2 ? [] : [parts.join('   ')]; // along one axis: nothing to add
    if (free.length) small.push(free.length < 2 ? `free point on ${one(free[0])}` : `free points on ${free[0] === free[1] ? `${free[0]}s` : free.map(one).join(' and ')}`);
    small.push(MESH);
    this._dimension(ctx, this._drawn(m, m.points), `${m.more.approximate ? '≈ ' : ''}${mm(m.value)}${this._apart(m)}`, small);
  }

  /** A dimension line between two points of the scene, with its text. */
  _dimension(ctx, ends, text, small) {
    const [a, b] = ends.map((p) => this._at(p));
    for (const p of ends) this._dot(ctx, p);
    if (!a || !b) return;
    // The dimension line stands beside the model, and extension lines lead to it from the two points.
    const { way, off, by } = this._beside(ends, a, b), beside = (p, pixels) => p.clone().addScaledVector(way, pixels * by);
    for (const p of ends) this._line(ctx, [beside(p, 7), beside(p, off + 6)], { width: 1 });
    this._line(ctx, ends.map((p) => beside(p, off)), { arrows: 2 });
    const middle = ends[0].clone().lerp(ends[1], 0.5), from = this._at(middle), to = this._at(beside(middle, off));
    if (!from || !to) return;
    const l = Math.hypot(to[0] - from[0], to[1] - from[1]) || 1;
    this._label(ctx, to, text, small, [(to[0] - from[0]) / l, (to[1] - from[1]) / l], Math.hypot(b[0] - a[0], b[1] - a[1]), l);
  }

  /**
   * Where the dimension line between two points of the scene stands: `off` pixels away along `way`, a
   * direction in the scene; `by`: mm along it that are a pixel. It is the axis across the line that leaves
   * the model soonest and is seen well, or, for a line across no axis, the direction across it in the picture.
   * The line is beside the model in the picture, or, where that is too far or out of sight, near its points.
   * `a` and `b`: the two points in the picture.
   */
  _beside([p, q], a, b) {
    const { box, navigation, stage, toolbar } = this.viewer, pixel = navigation.pixelAt(p.clone().lerp(q, 0.5)), line = q.clone().sub(p).normalize();
    const { matrixWorld } = navigation.camera, eye = new V3().setFromMatrixColumn(matrixWorld, 2), flat = (v) => v.clone().addScaledVector(eye, -v.dot(eye));
    const seen = flat(line), ways = [], rim = [];
    for (const x of [box.min.x, box.max.x]) for (const y of [box.min.y, box.max.y]) for (const z of [box.min.z, box.max.z]) {
      const c = this._at(new V3(x, y, z));
      rim.push(c ? (c[0] - a[0]) * (b[1] - a[1]) - (c[1] - a[1]) * (b[0] - a[0]) : NaN); // how far it is from the line, on which side
    }
    const offer = (way) => {
      const size = flat(way).length(); // how much of its length is seen
      const past = [0, 1, 2].reduce((sum, k) => sum + Math.max(way.getComponent(k) * box.min.getComponent(k), way.getComponent(k) * box.max.getComponent(k)), 0);
      const space = Math.max(0, past - Math.min(way.dot(p), way.dot(q))) * size / pixel; // to the end of the model
      const by = pixel / size, end = this._at(p.clone().addScaledVector(way, 20 * by)); // 20 pixels on
      const step = end ? ((end[0] - a[0]) * (b[1] - a[1]) - (end[1] - a[1]) * (b[0] - a[0])) / 20 : 0;
      const picture = Math.max(0, ...rim.map((r) => r / step)), off = picture + 22;
      const inside = (c) => c && c[0] > 0 && c[0] < stage.width && c[1] > 0 && c[1] < stage.height - (toolbar?.height ?? 0);
      const free = picture <= BESIDE && [p, q].every((c) => inside(this._at(c.clone().addScaledVector(way, off * by))));
      ways.push({ way, by, off: free ? off : Math.min(space, NEAR) + 22, clear: free ? picture : BESIDE + space });
    };
    for (const k of [0, 1, 2]) for (const side of [1, -1]) {
      const way = new V3().setComponent(k, side), across = flat(way);
      if (Math.abs(way.dot(line)) < 0.01 && across.length() > 0.35 && across.clone().cross(seen).length() > across.length() * seen.length() * 0.4 - 1e-6) offer(way);
    }
    if (!ways.length) {
      const across = new V3().crossVectors(eye, line);
      if (across.length() < 0.01) across.setFromMatrixColumn(matrixWorld, 0);
      for (const side of [1, -1]) offer(across.clone().normalize().multiplyScalar(side));
    }
    return ways.reduce((best, w) => (w.clear < best.clear - 1 ? w : best));
  }

  _angle(ctx, m) {
    const by = m.objects[0].offset, text = m.text ?? `${m.more.approximate ? '≈ ' : ''}${m.value.toFixed(1)}°${this._apart(m)}`;
    const picks = m.points.map((p, i) => p.clone().add(m.objects.at(i ? -1 : 0).offset));
    if (!m.corner) { // parallel
      this._line(ctx, picks, { dash: [4, 4] });
      for (const p of picks) this._dot(ctx, p);
      const [a, b] = picks.map((p) => this._at(p));
      if (a && b) this._label(ctx, [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2], text, ['parallel', MESH]);
      return;
    }
    const corner = m.corner.clone().add(by), size = this.viewer.navigation.pixelAt(corner) * 74, [u, w] = m.legs;
    const side = w.clone().addScaledVector(u, -w.dot(u));
    if (side.lengthSq() < 1e-12) side.set(0, 0, 0); else side.normalize();
    const full = THREE.MathUtils.degToRad(m.value), on = (t, r = size) => corner.clone().addScaledVector(u, Math.cos(t) * r).addScaledVector(side, Math.sin(t) * r);
    for (const [i, leg] of m.legs.entries()) {
      const far = Math.max(size * 1.18, picks[i].clone().sub(corner).dot(leg));
      this._line(ctx, [corner, corner.clone().addScaledVector(leg, far)], { width: 1.1 });
      this._dot(ctx, picks[i]);
    }
    this._line(ctx, Array.from({ length: 33 }, (_, i) => on(full * i / 32)), { arrows: 2 });
    const from = this._at(corner), to = this._at(on(full / 2, size * 1.05)), l = from && to && Math.hypot(to[0] - from[0], to[1] - from[1]);
    if (l) this._label(ctx, to, text, m.small ?? [MESH], [(to[0] - from[0]) / l, (to[1] - from[1]) / l]);
  }

  _radius(ctx, m) {
    const by = m.objects[0].offset, c = m.circle, center = c.center.clone().add(by), rim = m.points[1].clone().add(by);
    this._ring(ctx, c, by);
    this._line(ctx, [center, rim], { arrows: 1 });
    this._dot(ctx, center);
    const a = this._at(center), b = this._at(rim);
    if (!a || !b) return;
    // The label stands outside the circle.
    const l = Math.hypot(b[0] - a[0], b[1] - a[1]), x = l > 1 ? (b[0] - a[0]) / l : 1, y = l > 1 ? (b[1] - a[1]) / l : 0, sign = c.approximate ? '≈ ' : '';
    const known = m.basis, n = (v) => (known ? `${size(v, m)} mm` : mm(v));
    this._label(ctx, [b[0] + x * 30, b[1] + y * 30], `R ${sign}${n(c.radius)}`, [...(c.closed ? [`Ø ${sign}${n(c.radius * 2)}`] : []), ...(known ? source(m) : [MESH])], [x, y], 0, 0, b);
  }

  _ring(ctx, c, by) {
    const path = c.path.map((p) => p.clone().add(by));
    if (path.length < 2) return;
    this._line(ctx, c.closed ? [...path, path[0]] : path, { width: 2.2, color: this.viewer.stage.theme.accent });
  }

  /** What the cursor would pick: a square at a corner, a cross on an edge, a ring on a face. */
  _mark(ctx, pick) {
    const { accent, paper } = this.viewer.stage.theme, { point } = pick.named ?? pick, p = this._at(point.clone().add(pick.object.offset));
    if (!p || (pick.named && pick.named.kind !== 'corner')) return; // a face or an edge of the scene is marked as a whole
    if (pick.circle) { this._ring(ctx, pick.circle, pick.object.offset); return; }
    if (pick.ends && !pick.named) this._line(ctx, pick.ends.map((e) => e.clone().add(pick.object.offset)), { width: 2.2, color: accent });
    const path = new Path2D(), [x, y] = p;
    if (pick.kind === 'vertex' || pick.named) path.rect(x - 5, y - 5, 10, 10);
    else if (pick.kind === 'edge') { path.moveTo(x - 5, y - 5); path.lineTo(x + 5, y + 5); path.moveTo(x + 5, y - 5); path.lineTo(x - 5, y + 5); } else path.arc(x, y, 4, 0, 7);
    for (const [color, width] of [[paper, 4.5], [accent, 2]]) { ctx.strokeStyle = color; ctx.lineWidth = width; ctx.stroke(path); }
  }
}

/** A pick in the form of the schema `measure`. */
function asPick({ object: { id }, kind, number, point }) { return { body: id, ...(kind === 'corner' ? { point: point.toArray() } : { [kind]: number }) }; }

/** From the place of a part in the scene to that of the pose. */
function posed({ matrix, scene }) { return matrix.equals(scene) ? new THREE.Matrix4() : matrix.clone().multiply(scene.clone().invert()); }

/** Whether the program can be asked for the values between two picks: it knows the main build, with its parts as they stand in the scene to each other. */
function askable(a, b) {
  if (!a?.named || !b?.named || a.object.layer !== 'main' || b.object.layer !== 'main') return false;
  const [p, q] = [a, b].map(({ object }) => posed(object).elements);
  return a.object === b.object || p.every((v, i) => Math.abs(v - q[i]) < 1e-9);
}

/** A circle as points; it starts at `flat`. */
function turnAround(center, normal, flat, radius) {
  const side = new V3().crossVectors(normal, flat);
  return Array.from({ length: 96 }, (_, i) => i / 48 * Math.PI).map((t) => center.clone().addScaledVector(flat, Math.cos(t) * radius).addScaledVector(side, Math.sin(t) * radius));
}

/** The points of an arc one after the other. `flat` leads from its centre to a point of it. */
function inOrder(numbers, center, normal, flat, matrix) {
  const side = new V3().crossVectors(normal, flat), points = Array.from({ length: numbers.length / 3 }, (_, i) => new V3().fromArray(numbers, i * 3).applyMatrix4(matrix));
  const turn = (p) => { const d = p.clone().sub(center); return Math.atan2(d.dot(side), d.dot(flat)); };
  const all = points.map((p) => [turn(p), p]).sort((a, b) => a[0] - b[0]);
  // An arc of more than half a circle passes the far side: it begins after the widest gap.
  let start = 0, wide = all[0][0] + 2 * Math.PI - all.at(-1)[0];
  all.forEach(([t], i) => { if (i && t - all[i - 1][0] > wide + 1e-9) { wide = t - all[i - 1][0]; start = i; } });
  return [...all.slice(start), ...all.slice(0, start)].map(([, p]) => p);
}

/** Boxes around BLOCK lines or corners each, one after the other: most of them are far from the cursor. `points(i)`: the ends of one. */
function blocks(count, points) {
  return Array.from({ length: Math.ceil(count / BLOCK) }, (_, n) => {
    const from = n * BLOCK, to = Math.min(count, from + BLOCK), around = new THREE.Box3(), p = new V3();
    for (let i = from; i < to; i++) for (const end of points(i)) around.expandByPoint(p.fromArray(end));
    return { from, to, around };
  });
}

/** Distance in pixels from (x, y) to the line between two projected points, and how far along it in space. */
function nearest(a, b, x, y) {
  const dx = b[0] - a[0], dy = b[1] - a[1], t = Math.min(1, Math.max(0, ((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy || 1)));
  return { away: Math.hypot(a[0] + dx * t - x, a[1] + dy * t - y), along: t * a[2] / (b[2] + t * (a[2] - b[2])) };
}

// ---------- the measurements ----------

function distance(a, b) {
  const delta = b.point.clone().sub(a.point), value = delta.length(), curved = [!!a.approximate, !!b.approximate];
  return value < 1e-6 ? null : { kind: 'distance', value, unit: 'mm', points: [a.point, b.point], objects: [a.object, b.object], curved, more: { delta: delta.toArray(), approximate: curved.includes(true), picks: [a.kind, b.kind] } };
}

function radius({ circle, point, object }) {
  const { center, normal, path, closed } = circle, d = point.clone().sub(center), flat = d.addScaledVector(normal, -d.dot(normal)).normalize();
  // The line leads to the circle where it was picked, on an arc to a point of it.
  const rim = center.clone().addScaledVector(flat, circle.radius);
  if (!closed) rim.copy(path.reduce((a, b) => (b.distanceToSquared(rim) < a.distanceToSquared(rim) ? b : a)));
  return {
    kind: 'radius', value: circle.radius, unit: 'mm', points: [center, rim], objects: [object], circle,
    more: { diameter: circle.radius * 2, normal: normal.toArray(), approximate: circle.approximate },
  };
}

/** Between two edges, two faces, or an edge and a face: the angle that opens towards the two picked points. */
function angle(a, b) {
  const m = { kind: 'angle', unit: 'deg', value: 0, points: [a.point, b.point], objects: [a.object, b.object], corner: null, legs: null, more: { approximate: !!(a.approximate || b.approximate), picks: [a.kind, b.kind] } };
  const towards = (d, from, to) => (to.clone().sub(from).dot(d) < 0 ? d.clone().negate() : d.clone());
  if (a.normal && b.normal) {
    const line = new V3().crossVectors(a.normal, b.normal);
    if (line.length() < 1e-4) return m;
    line.normalize();
    // The point of the line both planes share that is nearest to the middle of the picks.
    const middle = a.point.clone().add(b.point).multiplyScalar(0.5), p = a.normal.dot(a.point), q = b.normal.dot(b.point), k = a.normal.dot(b.normal), s = 1 - k * k;
    m.corner = new V3().addScaledVector(a.normal, (p - q * k) / s).addScaledVector(b.normal, (q - p * k) / s);
    m.corner.addScaledVector(line, middle.sub(m.corner).dot(line));
    m.legs = [a, b].map((f) => towards(new V3().crossVectors(f.normal, line).normalize(), m.corner, f.point));
  } else if (a.direction && b.direction) {
    const cross = new V3().crossVectors(a.direction, b.direction), s = cross.lengthSq(), w = b.point.clone().sub(a.point);
    if (s < 1e-8) return m;
    m.corner = a.point.clone().addScaledVector(a.direction, new V3().crossVectors(w, b.direction).dot(cross) / s);
    const other = b.point.clone().addScaledVector(b.direction, new V3().crossVectors(w, a.direction).dot(cross) / s);
    m.legs = [towards(a.direction, m.corner, a.point), towards(b.direction, other, b.point)];
  } else {
    const [edge, face] = a.direction ? [a, b] : [b, a], steep = edge.direction.dot(face.normal);
    if (Math.abs(steep) < 1e-4) return m;
    m.corner = edge.point.clone().addScaledVector(edge.direction, face.point.clone().sub(edge.point).dot(face.normal) / steep);
    const up = towards(edge.direction, m.corner, edge.point), flat = up.clone().addScaledVector(face.normal, -up.dot(face.normal));
    if (flat.length() < 1e-4) flat.copy(face.point).sub(m.corner).addScaledVector(face.normal, -face.point.clone().sub(m.corner).dot(face.normal));
    if (flat.length() < 1e-4) flat.set(face.normal.y, face.normal.z, face.normal.x).cross(face.normal);
    m.legs = a === edge ? [up, flat.normalize()] : [flat.normalize(), up];
  }
  m.value = THREE.MathUtils.radToDeg(m.legs[0].angleTo(m.legs[1]));
  return m;
}
