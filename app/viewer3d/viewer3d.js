// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The 3D viewer. It knows
// parts, not documents. Millimetres, right-handed, Z up. Angles in degrees.
import * as THREE from '../vendor/three/build/three.module.js';

import { Apart } from './apart.js';
import { SNAP } from './compare.js';
import { Corner } from './corner.js';
import { AXES, Cutter } from './cutter.js';
import { el } from './dom.js';
import { dress } from './dress.js';
import { Focus } from './focus.js';
import { notWhenIdle } from './idle.js';
import { readLook, unfinished } from './looks.js';
import { OTHER, loadGLB, loadSTL } from './loading.js';
import { Materials } from './materials.js';
import { Measure } from './measure.js';
import { Names } from './names.js';
import { Navigation, VIEWS } from './navigation.js';
import { Part } from './part.js';
import { Picker } from './picker.js';
import { draw } from './picture.js';
import { Pose, movement } from './pose.js';
import { sizeKept } from './scene.js';
import { Selection, told } from './selection.js';
import { Stage } from './stage.js';
import { still } from './still.js';
import { THEMES } from './themes.js';
import { Toolbar } from './toolbar.js';
import { entry } from './topology.js';
import { ViewCube } from './viewcube.js';

const V3 = THREE.Vector3;
const MODES = ['real', 'shaded', 'shaded-edges', 'wireframe', 'hidden-line', 'xray'];
const list = (ids) => (ids == null ? [] : typeof ids === 'string' ? [ids] : [...ids]);
/** The two builds that can be shown over each other. `color` marks what only this one has, `opacity` is that of the mark. */
const LAYERS = { main: { visible: true, color: '#1f9d55', opacity: 1 }, other: { visible: true, color: '#e0402f', opacity: 0.6 } };
const UNKNOWN = 0.05;   // mm a triangle may be from the true surface when the scene does not say it

export class Viewer3D {
  /**
   * @param {{ toolbar?: boolean, viewCube?: boolean, still?: boolean, measure?: ({ a, b }) => Promise<object> }} options
   *   still: nothing is animated; measure: asks the program for the values between two picks (schema `measure`)
   */
  constructor(element, { toolbar = true, viewCube = true, still = false, measure = null } = {}) {
    this.still = still;
    this.program = measure;
    this.objects = new Map();
    this.isolated = null;
    this.pose = null;     // the Pose that moves parts, or null
    this.layers = structuredClone(LAYERS);
    this.about = {};      // per layer: what the file of its scene says about itself
    this.comparing = false; // both builds are shown: what only one of them has is coloured
    this.ghost = null;    // { ids: Set of the parts that stay as they are, opacity of all others }
    this.focus = new Focus(this); // parts that are looked at closely, or none
    this.regions = [];    // places on parts that are marked: { id, box: Matrix4 from the scene to the unit box, at, label }
    this.looks = new Map(); // of the library, by id: what readLook makes of them
    this.appearances = {};
    this.display = { mode: 'real', projection: 'perspective', grid: null, shadows: true, theme: 'light', legend: true };
    this.section = { enabled: false, axis: 'x', offset: null, flip: false, cap: true };
    this.plane = null;    // of the section, in the scene
    this.apart = new Apart(this);
    this.deep = 1;        // strength of the perspective
    this.refit = null;    // { ids } of a fit that was asked for while the viewer had no size
    this.loads = { main: 0, other: 0 }; // raised by a replacing load, by removeLayer() and by clear(): an older load is then dropped
    this.listeners = new Map();
    this.cleanup = [];
    // places: where the parts are; ground: their size; cut: the cut faces
    this.dirty = { scene: true, places: false, ground: true, cut: false };
    this.box = new THREE.Box3();
    this.bounds = new THREE.Sphere(new V3(), 100);

    this.root = el('div', 'v3d', element);
    const style = el('link', '', this.root);
    style.rel = 'stylesheet';
    style.href = new URL('./viewer3d.css', import.meta.url).href;
    this.styled = new Promise((done) => { style.onload = style.onerror = done; });
    this.surface = el('div', 'v3d-surface', this.root);
    this.surface.tabIndex = 0;
    this.materials = new Materials();
    this.stage = new Stage(this.surface, this.materials.uniforms, this.materials.path);
    this.materials.studio = () => this.stage.studio.texture;
    this.materials.resting = this.stage.room.uniforms.resting;
    this.stage.setLook(this.display.theme, true);
    this.waiting = []; // for the picture to be finished
    this.selection = new Selection(this);
    this.picker = new Picker(this);
    this.cutter = new Cutter(this);
    this.measure = new Measure(this, this.root);
    this.navigation = new Navigation(this.surface, {
      still,
      pick: (x, y) => this._pick(x, y)?.point ?? null,
      sphere: () => this.bounds,
      corners: (ids) => this._corners(ids),
      covered: () => this.toolbar?.height ?? 0,
      corner: () => this.cube?.corner ?? null,
      beside: () => this.names?.room ?? 0,
      changed: () => { this.moved = true; this._invalidate(); },
      click: (e) => this.selection.click(e),
      fit: () => this.fit(),
    });
    this.names = new Names(this, this.root);
    this.corner = new Corner(this, this.root);
    this.pivot = el('div', 'v3d-pivot', this.root);
    this.pivot.hidden = true;
    if (viewCube) {
      this.cube = new ViewCube(this.root, {
        view: (azimuth, elevation) => this._look(azimuth ?? this._quarter(), elevation, true),
        home: () => this.setView('iso'),
        turn: (dx, dy) => this.navigation.orbit(this.box.isEmpty() ? new V3() : this.box.getCenter(new V3()), dx, dy),
      });
    }
    if (toolbar) this.corner.avoid(this.toolbar = new Toolbar(this, this.root));

    this._listen(this.surface, 'pointermove', (e) => { if (!e.buttons) { this.cursor = [e.clientX, e.clientY]; this._invalidate(); } });
    this._listen(this.surface, 'pointerleave', () => { this.cursor = this.measure.spot = null; this.selection.hover(null); this._invalidate(); });
    this._listen(this.surface, 'dblclick', (e) => { if (!this.measure.active) this._emit('open', { id: this._pick(e.clientX, e.clientY)?.object.id ?? null }); });
    this._listen(this.surface, 'keydown', (e) => { if (e.key === 'Escape' && this.selection.escape()) e.stopPropagation(); }); // the page has a use for it too
    this._listen(window, 'resize', () => this._resize()); // also a change of the pixel ratio
    this.observer = new ResizeObserver(() => this._resize());
    this.observer.observe(this.root);
    this._resize();
    this._warm();
  }

  /**
   * Ask for the programs of a plain body and of its highlight before there is one. The graphics driver needs some tenths
   * of a second for them. It makes them while the scene is built and read, and the first picture does not wait.
   */
  _warm() {
    const part = new Part(Float32Array.of(0, 0, 0, 1, 0, 0, 0, 1, 0), [0, 1, 2, 0, 2, 1]); // closed, as a body is
    this._add({ id: 'warm', name: '', part, matrix: new THREE.Matrix4(), material: null, meta: {} });
    this.stage.prepare(this.navigation.camera, this.materials.planes);
    this.stage.warm(this.navigation.camera, part);
    this.removeObject('warm');
  }

  /** Remove the viewer from the page and free what it holds. It cannot be used afterwards. */
  dispose() {
    this.disposed = true;
    this.clear();
    cancelAnimationFrame(this.request);
    notWhenIdle(this.apart.idle);
    this.observer.disconnect();
    for (const undo of this.cleanup) undo();
    this.navigation.dispose();
    this.toolbar?.dispose();
    this.corner.dispose();
    this.cutter.dispose();
    this.materials.dispose();
    this.stage.dispose();
    this.listeners.clear();
    this.root.remove();
  }

  /** What the file of the shown scene says about itself, its `asset.extras`, or null. */
  get asset() { return this.about.main ?? null; }

  // ---------- parts ----------

  /** Add a part, or replace the one with the same id. `matrix`: 16 numbers, row by row; it may turn, move and mirror. */
  addObject({ id, name = id, positions, indices = null, normals, matrix, material = null, meta = {} }) {
    const part = new Part(Float32Array.from(positions), indices, { normals: normals && Float32Array.from(normals) });
    this._add({ id, name, part, matrix: matrix ? new THREE.Matrix4().set(...matrix) : new THREE.Matrix4(), material, meta });
  }

  _add({ id, name, part, matrix, material, meta, look = {}, faceLooks = new Map(), designed = 1, layer = 'main', state = {} }) {
    if (!id) throw new Error('A part needs an id.');
    sizeKept(matrix, id);
    if (this.objects.has(id)) this.removeObject(id);
    part.users = (part.users ?? 0) + 1;
    const mesh = new THREE.Mesh(part.geometry), lines = new THREE.Mesh(part.lines), hidden = new THREE.Mesh(part.lines);
    for (const m of [mesh, lines, hidden]) {
      m.matrixAutoUpdate = false;
      this.stage.parts.add(m);
    }
    // Pushed back so that lines show on the faces. Without lines only by the little that keeps two parts apart: each triangle
    // moves by its own slope, and the shade in the corners would show a pale seam between the small triangles of a net.
    mesh.onBeforeRender = (renderer, scene, camera, geometry, m) => {
      if (!m.polygonOffset) return;
      const lined = object.lines.visible || object.hidden.visible ? 1 : 0;
      m.polygonOffsetFactor = lined + object.back;
      m.polygonOffsetUnits = lined + 100 * object.back;
    };
    lines.renderOrder = 1;
    hidden.renderOrder = 2;
    const object = {
      id, layer, base: layer === 'other' ? id.slice(OTHER.length) : id, // the name of the body in its build
      name, part, mesh, lines, hidden, cap: null, quick: [], lean: this.objects.size % 2, back: 0,
      scene: matrix, matrix, mirrored: matrix.determinant() < 0, // its place in the scene; the one it has now, posed
      home: part.box.clone().applyMatrix4(matrix), offset: new V3(), // assembled; how far it is from there now
      material, meta, look, faceLooks, visible: true, stated: true, color: null,
      designed, opacity: 1, ...state, // the opacity that the design sets, and the page's, by which it is multiplied
    };
    this.objects.set(id, object);
    this._place(object);
    dress(this, object);
    this._rebuilt();
  }

  removeObject(id) {
    this._remove(id);
    this.focus.keep();
  }

  _remove(id) {
    const o = this.objects.get(id);
    if (!o) return;
    this.stage.parts.remove(o.mesh, o.lines, o.hidden);
    this.cutter.drop(o);
    if (!--o.part.users) o.part.dispose();
    this.objects.delete(id);
    this.selection.drop(o);
    this.measure.drop(o);
    this._rebuilt();
  }

  clear() {
    for (const layer of Object.keys(LAYERS)) this.loads[layer]++;
    for (const id of [...this.objects.keys()]) this.removeObject(id);
    this.isolated = this.ghost = this.pose = null;
    this.focus.drop();
    this.regions = [];
    this.about = {};
    this.layers = { main: { ...LAYERS.main }, other: { ...LAYERS.other } };
    this.toolbar?.sync();
    this._cutParts();
    this.materials.sweep(new Set());
  }

  /** Add an STL file as a part. True when it was added, false when it was dropped as in `loadGLB`. */
  loadSTL(url, options) { return loadSTL(this, url, options); }

  /**
   * Add the parts of a scene. `layer`: 'main', or 'other' for another build that is laid over it; the ids of that one
   * start with 'other:'. A replacing load replaces the parts of its layer and keeps the view, and selection, visibility,
   * isolation, colour and opacity of the ids that still exist, but no selected face or edge: their numbers change with
   * every build. A new scene in the main layer ends a pose.
   * @returns {Promise<object|null|false>} what the file says about itself, its `asset.extras`, or null; a
   *   replacing load of the main layer keeps it as `asset`. False when a later load has replaced the layer, or it was
   *   cleared: then this one was dropped and nothing is changed
   */
  loadGLB(url, options) { return loadGLB(this, url, options); }

  // ---------- two builds over each other ----------

  /**
   * How a build is shown. While both are, what only one of them has is drawn in the `color` of its layer: in the main
   * one what was added, in the other one what was removed; what both have is grey. `opacity` is that of the coloured
   * parts over the other build. What is said about a body of the main layer, hidden, isolated, faded, ghosted or posed,
   * holds for the same body of the other one. A faded or ghosted body is not compared.
   */
  setLayer(layer, { visible, color, opacity }) {
    known(layer);
    const own = this.layers[layer];
    if (visible !== undefined) own.visible = !!visible;
    if (color !== undefined) own.color = color ?? LAYERS[layer].color;
    if (opacity !== undefined) own.opacity = Math.min(1, Math.max(0, opacity));
    this._dressAll();
    this.toolbar?.sync();
  }

  /** Take a build away, with what was set for it. Without another build the main one is shown. */
  removeLayer(layer) {
    known(layer);
    this.loads[layer]++;
    for (const o of [...this.objects.values()]) if (o.layer === layer) this.removeObject(o.id);
    delete this.about[layer];
    this.layers[layer] = { ...LAYERS[layer] };
    this.layers.main.visible = true;
    this._dressAll();
    this.toolbar?.sync();
  }

  /** The same body in the main layer, or undefined. */
  _twin(o) { return o.layer === 'other' ? this.objects.get(o.base) : undefined; }

  /** How far the two builds may be apart and still count as the same, mm: as far as the triangles of both can be from the true surfaces. */
  get tolerance() { return ['main', 'other'].reduce((sum, layer) => sum + (this.about[layer]?.chordMm ?? UNKNOWN), 0.001); }

  /** What counts as the same in the picture as it stands, mm: `tolerance`, and what a picture of this size cannot show. */
  get sameWithin() { const nav = this.navigation; return this.tolerance + SNAP * nav.pixelAt(nav.focus); }

  // ---------- focus and pose ----------

  /** Show everything except these parts as ghosts, `opacity` 0 (not at all) to 1. Ghosts cannot be picked. null: no ghosts. */
  setGhost(ids, opacity = 0.15) {
    this.ghost = ids == null ? null : { ids: new Set(list(ids)), opacity: Math.min(1, Math.max(0, opacity)) };
    this._dressAll();
  }

  /**
   * Look at some parts closely: the camera goes to them, they are shown solid, in their own material, and all others as
   * ghosts. It lies over what `setOpacity`, `setVisible`, `isolate` and `setGhost` say, and works while the parts are
   * apart or cut. Parts that are hidden stay so, but not the ones in the focus.
   * @param {string|string[]|null} ids null: back to all parts, and to the view that was there before
   * @param {{ rest?: number }} how opacity of the others, 0 to 1. With the same ids only this changes, and the view stays
   */
  setFocus(ids, { rest } = {}) { this.focus.set(ids == null ? null : list(ids), rest); }

  /** Light a part up, as the mouse does it in the picture, and send no event. null: none. */
  setHover(id) {
    this.selection.named = this.objects.get(id) ?? null;
    this._invalidate();
  }

  /**
   * Mark in green what of a part lies inside a box, with a label. null or an empty list: nothing.
   * @param {{ id, matrix: number[], size: number[], label?: string }[]} regions `matrix`, 16 numbers row by row: the
   *   place of the middle of the box in the scene; it goes with the part when that is moved. `size` in mm
   */
  setHighlight(regions) {
    this.regions = (regions ?? []).map(({ id, matrix, size, label = '' }) => {
      const box = new THREE.Matrix4().set(...matrix);
      sizeKept(box, `the region on ${id}`);
      if (size.length !== 3 || !size.every((v) => v > 0)) throw new Error(`The size of the region on ${id} is not three lengths in mm.`);
      return { id, label, size: new V3(...size), place: box, box: box.clone().invert() };
    });
    this._invalidate();
  }

  /**
   * Put parts at other places, as a joint moves them. Each call says all of it: a part that is not named stands where the
   * scene has it, and with null all do. What was measured on a part that moves is forgotten.
   * @param {Record<string, number[]> | null} places id -> 16 numbers, row by row
   */
  setPose(places) { this._pose(places && new Pose(places, false)); }

  /**
   * How far the parts were moved from where the scene has them, to pose another viewer in the same way with `setMoves`.
   * @returns {Record<string, number[]> | null} id -> 16 numbers, row by row: the movement in the scene; null without a pose
   */
  getMoves() {
    return this.pose?.moves(this.objects) ?? null;
  }

  /**
   * Like `setPose`, with movements instead of places: each part is moved from where its own scene has it. So the parts of
   * another build move in the same way, although some of them stand elsewhere in it.
   * @param {Record<string, number[]> | null} moves id -> 16 numbers, row by row
   */
  setMoves(moves) { this._pose(moves && new Pose(moves, true)); }

  _pose(pose) {
    this.pose = pose || null;
    this._takePose();
  }

  _takePose() {
    let any = false;
    for (const o of this.objects.values()) {
      const to = this.pose?.place(o, this._twin(o)) ?? o.scene;
      if (to.equals(o.matrix)) continue;
      const by = movement(o.matrix, to);
      o.matrix = to;
      o.mirrored = to.determinant() < 0;
      this._place(o);
      this.measure.moved(o, by);
      any = true;
    }
    if (any) this._changed();
  }

  // ---------- look ----------

  /**
   * Show the parts in the looks of the library. A look belongs to the parts whose material in the scene has its id as
   * name; other parts keep what the scene says. Each call replaces all looks. What cannot be drawn of a look is left out
   * and listed in `getState().unfinished`.
   * @param {object[]} looks as `GET api/looks` lists them
   */
  setLooks(looks) {
    if (!Array.isArray(looks)) throw new Error('setLooks takes the list of looks.');
    this.looks = new Map(looks.map((look) => [look.id, readLook(look)]));
    this._dressAll();
  }

  /** Change single values of the look of a material, by its name; for display only. They go before those of `setLooks`. */
  setAppearances(looks) {
    Object.assign(this.appearances, looks);
    this._dressAll();
  }

  setVisible(ids, visible) { this._each(ids, (o) => { o.visible = visible; }, true); }
  /** Make parts clearer, 0 to 1; 1 is as designed, also for a body that the design itself makes clear. */
  setOpacity(ids, opacity) { this._each(ids, (o) => { o.opacity = Math.min(1, Math.max(0, opacity)); }, true); }
  setColor(ids, color) { this._each(ids, (o) => { o.color = color; }); }

  /** Show only these parts; null shows all again. */
  isolate(ids) {
    this.isolated = ids == null ? null : new Set(list(ids));
    this._dressAll();
  }

  /**
   * `mode`: 'real' shows the parts in the light of a room, without lines; the technical view is 'shaded-edges'. `grid`: null
   * is none in the realistic view and one in all others.
   * `legend`: what the colours of two builds over each other say, on the page; a page that says it itself switches it off.
   */
  setDisplay(display) {
    const next = { ...this.display, ...display };
    if (!MODES.includes(next.mode)) throw new Error(`Unknown display mode: ${next.mode}`);
    if (!THEMES[next.theme]) throw new Error(`Unknown theme: ${next.theme}`);
    if (!['perspective', 'orthographic'].includes(next.projection)) throw new Error(`Unknown projection: ${next.projection}`);
    this.display = next;
    this.root.dataset.theme = next.theme;
    this.stage.setLook(next.theme, next.mode === 'real');
    if (next.projection !== this.navigation.projection) this.navigation.setProjection(next.projection);
    this._dressAll();
    this.toolbar?.sync();
  }

  /** Whether the grid is there. */
  get grid() { return this.display.grid ?? this.display.mode !== 'real'; }

  _each(ids, change, moved) {
    for (const id of list(ids)) {
      const o = this.objects.get(id), same = this.objects.get(OTHER + id);
      if (o) { change(o); dress(this, o); }
      if (o && same) dress(this, same);
    }
    if (moved) this._changed(); else this._invalidate(true);
  }

  _dressAll() {
    this.comparing = this._bothShown();
    for (const o of this.objects.values()) dress(this, o);
    this._changed();
  }

  _bothShown() {
    const { main, other } = this.layers;
    return main.visible && other.visible && ['main', 'other'].every((layer) => { for (const o of this.objects.values()) if (o.layer === layer) return true; return false; });
  }

  _shown(o) {
    const { isolated } = this, twin = this._twin(o), ghost = this._ghosted(o);
    if (!this.layers[o.layer].visible) return false;
    if (!this.focus.has(o)) {
      if (isolated && !isolated.has(o.id) && !isolated.has(o.base)) return false;
      if (twin ? !twin.visible || (o.stated && !o.visible) : !o.visible) return false; // when only the scene hides it, the same body in the main layer decides
    }
    if (this.comparing && o.layer === 'other' && (ghost || this._opacity(twin ?? o) < 1)) return false;
    return ghost ? this.faint > 0 : this._opacity(o) * (this.comparing ? 1 : o.designed) > 0;
  }

  /** The opacity that the page has given a part, unless it has the focus. */
  _opacity(o) { return this.focus.has(o) ? 1 : o.opacity; }

  /** That of the ghosts. */
  get faint() { return this.focus.ids ? this.focus.rest : this.ghost?.opacity ?? 0; }

  _ghosted(o) { return this.focus.ids ? this.focus.fades(o) : !!this.ghost && !this.ghost.ids.has(o.id) && !this.ghost.ids.has(o.base); }

  // ---------- section and explode ----------

  /**
   * Cut the scene at a plane across an axis. The side of the smaller coordinates stays, with `flip` the
   * other one. Without an offset the plane stays; on another axis it goes through the middle of the visible parts.
   */
  setSection(section) {
    const was = this.section, next = { ...was, ...section };
    if (!AXES.includes(next.axis)) throw new Error(`Unknown axis: ${next.axis}`);
    if (section.offset === undefined) next.offset = next.axis === was.axis ? was.offset : null;
    if (next.offset !== null && !Number.isFinite(next.offset)) throw new Error('The offset of a section is a number in mm.');
    if (next.enabled && next.offset === null) next.offset = this._range(next.axis)[2];
    this.section = next;
    this.cutter.step(was, next);
    const side = next.flip ? 1 : -1;
    // A little off the asked place, where faces of the parts often lie: a plane in a face has no clear side.
    this.plane = next.enabled ? new THREE.Plane(new V3().setComponent(AXES.indexOf(next.axis), side), -side * next.offset + 0.0007) : null;
    this.materials.setPlane(this.plane);
    this.stage.setPlane(this.plane);
    if (next.enabled !== was.enabled || next.cap !== was.cap) this._dressAll();
    this._changed();
    this.toolbar?.sync();
  }

  /** Lowest, highest and middle coordinate of the visible parts along an axis. */
  _range(axis) {
    this._settle();
    return this.box.isEmpty() ? [0, 0, 0] : [this.box.min[axis], this.box.max[axis], (this.box.min[axis] + this.box.max[axis]) / 2];
  }

  /** How far the assembly is pulled apart, as it was asked for, 0 to 1. */
  get explode() { return this.apart.to; }

  /**
   * Pull the assembly apart: 0 is assembled, 1 fully apart. The camera goes along and keeps the parts in view.
   * @param {{ over?: number, names?: Record<string, string> | null }} options over: ms in which the parts go there;
   *   names: what stands at the parts by id, null for nothing; without it the names stay on or off, as they are
   */
  setExplode(t, { over = 0, names } = {}) {
    if (!Number.isFinite(t)) throw new Error('Explode takes a number from 0 to 1.');
    if (names) this.names.call(names);
    if (names !== undefined) this.showNames(!!names);
    this.apart.set(t, over);
    this._invalidate();
    this.toolbar?.sync();
  }

  /** Whether the names stand at the parts while they are apart. */
  showNames(on) {
    if (on !== this.names.on) this.apart.along(() => { this.names.on = on; }, { animate: true });
    this.apart.reshape(); // the names take room
    this._invalidate();
    this.toolbar?.sync();
  }

  _cutParts() {
    this.dirty.cut = false;
    this.cutter.update();
  }

  // ---------- view ----------

  /** A standard view by name, or `{ position, target }`. The parts fill the picture in a standard view. */
  setView(view, { animate = true } = {}) {
    if (typeof view === 'string') {
      if (!VIEWS[view]) throw new Error(`Unknown view: ${view}`);
      return this._look(...VIEWS[view], animate);
    }
    const target = new V3(...view.target), o = new V3(...view.position).sub(target), distance = o.length();
    if (!distance) throw new Error('Position and target of a view must differ.');
    o.divideScalar(distance);
    const upright = Math.abs(o.z) > 0.99999, up = view.up ?? [0, 1, 0];
    this.refit = null;
    this.navigation.go({
      focus: target, distance, elevation: Math.asin(Math.min(1, Math.max(-1, o.z))),
      azimuth: upright ? Math.atan2(-up[0] * Math.sign(o.z), up[1] * Math.sign(o.z)) : Math.atan2(o.x, -o.y),
    }, animate);
  }

  _look(azimuth, elevation, animate) { this._show(undefined, { azimuth, elevation }, animate); }

  _quarter() { return Math.round(this.navigation.azimuth / (Math.PI / 2)) * Math.PI / 2; }

  /** The parts fill the picture, seen from where the view is, or from another direction, in radians. */
  fit(ids, { animate = true, azimuth, elevation } = {}) {
    const { navigation } = this;
    this._show(ids, { azimuth: azimuth ?? navigation.azimuth, elevation: elevation ?? navigation.elevation }, animate);
  }

  /** Go to the view that shows these parts; without `ids` those in the focus with some room around them, or all. While the viewer has no size it goes there at once, and fits again when it gets one. */
  _show(ids, to, animate) {
    const sized = this._sized();
    if (sized) this._resize();
    this.refit = sized ? null : { ids };
    const { focus, navigation } = this, close = ids == null && focus.ids, all = close && navigation.framing(undefined, to.azimuth, to.elevation).distance;
    const view = { ...to, ...navigation.framing(close ? [...close] : ids, to.azimuth, to.elevation, close ? (near) => focus.distance(near, all) : undefined) };
    navigation.go(view, animate && sized);
  }

  _sized() { return this.root.clientWidth > 0 && this.root.clientHeight > 0; }

  _corners(ids) {
    this._settle();
    const only = ids == null ? null : new Set(list(ids)), out = [];
    for (const o of this.objects.values()) {
      if (only ? !only.has(o.id) : !this._shown(o)) continue;
      const { min, max } = o.part.box;
      for (let i = 0; i < 8; i++) out.push(new V3(i & 1 ? max.x : min.x, i & 2 ? max.y : min.y, i & 4 ? max.z : min.z).applyMatrix4(o.mesh.matrixWorld));
    }
    return out;
  }

  /**
   * The picture without the controls around it, as the bytes of a PNG file.
   * @param {{ width?: number, height?: number, clear?: boolean, view?: string }} options clear: only the parts and their soft shadow, on
   *   nothing, for a page of any brightness; view: a standard view that all visible parts fill, whatever the viewer shows
   */
  async screenshot(options) { return still(this, options); }

  /** What is set in the viewer, as plain data. */
  getState() {
    const parts = {};
    for (const { id, visible, opacity, color } of this.objects.values()) if (!visible || opacity < 1 || color) parts[id] = { visible, opacity, color };
    return {
      view: this._view(), display: { ...this.display }, section: { ...this.section }, explode: this.explode, names: this.names.on, tool: this.measure.tool,
      selected: [...this.selection.parts], faces: this.selection.list('face'), edges: this.selection.list('edge'), isolated: this.isolated && [...this.isolated], parts,
      layers: structuredClone(this.layers), ghost: this.ghost && { except: [...this.ghost.ids], opacity: this.ghost.opacity }, focus: this.focus.state, posed: this.pose?.ids ?? null,
      sameWithinMm: this.comparing ? this.sameWithin : null,
      unfinished: unfinished(this.objects.values(), this.looks),
    };
  }

  // ---------- picking ----------

  /**
   * Mark parts, faces and edges as selected. A part with a selected face or edge is not marked as a whole.
   * Only a choice made by the user in 3D is sent as a `select` event.
   * @param {{ faces?: { id, face }[], edges?: { id, edge }[] }} more their numbers are places in the topology of the scene
   */
  select(ids, more) {
    this.selection.set(list(ids), more);
  }

  /** The ids of the parts that are selected as a whole: a Set, to read only. */
  get selected() { return this.selection.parts; }

  /** The parts that the section plane cuts: a Map with their outlines, to read only. */
  get cut() { return this.cutter.outlines; }

  /** What the scene says about a face or an edge, in coordinates of the document, or null when it names none. */
  info({ id, face, edge }) {
    const o = this.objects.get(id);
    return o ? entry(o.part, face === undefined ? 'edge' : 'face', face ?? edge, o.matrix) : null;
  }

  /** What a click does. Leaving the measuring tools removes the measurements. */
  setTool(tool) {
    this.measure.setTool(tool);
    this.selection.hover(null);
    if (!this.measure.active) this.measure.clear();
    this.surface.dataset.tool = tool;
    this.toolbar?.sync();
    this._invalidate();
  }

  /**
   * What lies under a point of the page, in the words of the `hover` event; null when nothing does. Nothing is marked
   * and no event is sent, and a button of the mouse may be down: for a page that lets something be dropped on a part.
   * @param {'select' | 'select-face' | 'select-edge'} tool what is looked for; not the tool that is in use
   */
  at(clientX, clientY, tool = 'select') {
    if (!['select', 'select-face', 'select-edge'].includes(tool)) throw new Error(`There is nothing to find with ${tool}.`);
    const hit = this._under(clientX, clientY, tool);
    return hit && { id: hit.object.id, ...told(hit) };
  }

  /** What a tool would select under a point of the page. */
  _under(clientX, clientY, tool = this.measure.tool) {
    return tool === 'select' ? this._pick(clientX, clientY) : this.measure.named(clientX, clientY, [tool.slice('select-'.length)]);
  }

  /** The visible part under a point of the page. With a focus also one of the others, where none in the focus is. */
  _pick(clientX, clientY) {
    const ray = this.picker.ray(clientX, clientY);
    return this.picker.cast(ray) ?? (this.focus.ids ? this.picker.cast(ray, { ghosts: true }) : null);
  }

  // ---------- frame ----------

  /** Put a part at its place in the scene. */
  _place(o) {
    this.apart.offset(o);
    o.mesh.matrix.makeTranslation(o.offset).multiply(o.matrix);
    for (const m of [o.mesh, o.lines, o.hidden]) { m.matrix.copy(o.mesh.matrix); m.updateMatrixWorld(true); }
    o.inverse = o.mesh.matrixWorld.clone().invert();
    o.box = o.part.layered && tilted(o.mesh.matrix) ? boxOf(o.part.geometry.getAttribute('position'), o.mesh.matrix) : o.part.box.clone().applyMatrix4(o.mesh.matrix);
  }

  /** The set of parts changed. */
  _rebuilt() {
    if (this._bothShown() !== this.comparing) this._dressAll();
    this.apart.forget();
    this.dirty.places = true;
    this._changed();
  }

  /** The set of visible parts, or their places, changed. */
  _changed() {
    this.dirty.ground = this.dirty.cut = true;
    this._invalidate(true);
    this.apart.prepare();
  }

  /** Bring places and size of the scene up to date. */
  _settle() {
    const { dirty } = this;
    if (!dirty.places && !dirty.ground) return;
    const parts = [...this.objects.values()];
    if (dirty.places) {
      dirty.places = false;
      stagger(parts);
      if (this.apart.now && parts.length) this.apart.find();
      for (const o of parts) this._place(o);
    }
    if (!dirty.ground) return;
    dirty.ground = false;
    this.box.makeEmpty();
    for (const o of parts) if (this._shown(o)) this.box.union(o.box);
    this.stage.ground.lay(this.box, { grid: this.grid, shadows: this.display.shadows, real: this.display.mode === 'real' });
    if (!this.box.isEmpty()) {
      this.box.getBoundingSphere(this.bounds);
      this.size = this.bounds.radius;
      this.stage.room.lay(this.bounds);
      if (this.grid) this.bounds.radius = Math.hypot(this.stage.ground.reach * Math.SQRT2, this.bounds.radius);
    }
    this.navigation.update();
    this.toolbar?.sync();
  }

  _resize() {
    const w = Math.max(1, this.root.clientWidth), h = Math.max(1, this.root.clientHeight), ratio = Math.min(window.devicePixelRatio || 1, 3), again = this._sized() && this.refit;
    if (!again && w === this.stage.width && h === this.stage.height && ratio === this.stage.ratio) return;
    this._size(w, h, ratio);
    this.apart.reshape();
    if (again) { this.refit = null; this.fit(again.ids, { animate: false }); }
    this._render(true); // now, or the stretched old picture shows for one frame
    this._invalidate(true);
  }

  _size(width, height, ratio) {
    this.stage.resize(width, height, ratio);
    this.navigation.resize(width, height);
  }

  _invalidate(scene = false) {
    if (scene) this.dirty.scene = true;
    if (!this.disposed) this.request ??= requestAnimationFrame((now) => this._frame(now));
  }

  _frame(now) {
    this.request = null;
    if (this.refit) this._resize(); // shown again before a change of its size was told
    const apart = this.apart.step(now), more = this.navigation.step(now) || apart, moved = this.moved || more;
    if (this.cursor && !more) {
      if (this.measure.active) this.measure.move(...this.cursor); else this.selection.hover(this._under(...this.cursor));
      this.cursor = null;
    } else if (moved) this.measure.spot = null;
    const fresh = moved || this.dirty.scene, still = !this.cutter.moving;
    this._render(fresh);
    if (moved) {
      this.moved = false;
      this._emit('view', this._view());
    }
    const lit = this.stage.backdrop.step(now - (this.before ?? now));
    this.before = more || lit ? now : null;
    if (more) return this.navigation.owner.changed();
    if (lit) return this._invalidate(true);
    // Not in the same frame: what is dragged comes again in the next one, and no better picture is seen.
    if (!this.request && still && this.stage.refine(!fresh)) this._invalidate();
    if (!this.request && still) for (const done of this.waiting.splice(0)) done();
  }

  /** When nothing moves any more and the picture is as good as it gets: the realistic view needs 1.7 s for it. */
  async rested() { if (this.request || this.cutter.moving) await new Promise((done) => this.waiting.push(done)); }

  _render(scene) { draw(this, scene); }

  _view() {
    const n = this.navigation;
    return { position: n.focus.clone().addScaledVector(n.toEye, n.distance).toArray(), target: n.focus.toArray(), up: n.up.toArray() };
  }

  // ---------- events ----------

  on(name, fn) {
    if (!this.listeners.has(name)) this.listeners.set(name, new Set());
    this.listeners.get(name).add(fn);
    this.toolbar?.sync(); // a button that only asks is there when somebody answers
    return () => this.listeners.get(name)?.delete(fn);
  }

  _emit(name, detail) { for (const fn of this.listeners.get(name) ?? []) fn(detail); }

  _listen(target, name, fn) {
    target.addEventListener(name, fn);
    this.cleanup.push(() => target.removeEventListener(name, fn));
  }
}

/**
 * Draw each part a little farther back than the next smaller one: by hundredths of the depth that a face gains over one
 * pixel (corners are drawn to 1/256 of a pixel) and by some steps of the depth itself. So where faces of two parts lie in
 * one plane that of the smaller part is seen, not a pattern of both. All steps together stay below that of three pixels.
 */
function stagger(parts) {
  const size = new Map(parts.map((o) => [o, o.part.box.getSize(new V3()).length()])), step = Math.min(0.03, 3 / parts.length);
  [...parts].sort((a, b) => size.get(a) - size.get(b)).forEach((o, i) => { o.back = i * step; });
}

/** Whether it turns a part by more than quarter turns. */
const tilted = ({ elements: e }) => [0, 1, 2, 4, 5, 6, 8, 9, 10].some((i) => Math.abs(e[i]) > 1e-6 && Math.abs(e[i]) < 1 - 1e-6);

/** The box around all points of a part at its place. The one around its own box would be metres too large for many parts as one, such as a stair that lies on the ground. */
function boxOf(at, matrix) {
  const box = new THREE.Box3(), p = new V3();
  for (let i = 0; i < at.count; i++) box.expandByPoint(p.fromBufferAttribute(at, i).applyMatrix4(matrix));
  return box;
}

function known(layer) { if (!LAYERS[layer]) throw new Error(`Unknown layer: ${layer}`); }
