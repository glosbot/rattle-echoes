// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The section: where its plane cuts the parts, their cut faces and the outline around these.
import * as THREE from '../vendor/three/build/three.module.js';

import { LAST } from './clear.js';
import { cutFace } from './cutface.js';
import { cover } from './dress.js';
import { segmentQuads } from './part.js';
import { PASSES, inPass } from './passes.js';

const V3 = THREE.Vector3;
export const AXES = ['x', 'y', 'z'];
const REST = 150;  // ms without a step after which the plane rests
const STEPS = 3;   // that follow each other more quickly than this; with one more the plane is being dragged

export class Cutter {
  constructor(viewer) {
    this.viewer = viewer;
    /** The outline of the cut through each part, as BVH.slice gives it, in the scene. */
    this.outlines = new Map();
    /** A part is cut that no cut face can close: its mesh is open or turned inside out. */
    this.unfilled = false;
    /** The meshes of these parts, known from a cut at rest. */
    this.hollow = new WeakSet();
    /** What fills the parts while the plane is dragged: one sheet in the plane, and how many parts have it. */
    this.sheet = { geometry: null, many: 0 };
    this.steps = 0;
    this.last = -Infinity; // when the plane was moved, ms
    /** The drawn outlines, one for the parts of each pass. */
    this.contours = PASSES.map((_, pass) => {
      const contour = new THREE.Mesh();
      contour.visible = contour.frustumCulled = false;
      contour.renderOrder = LAST;
      inPass(contour, pass, true);
      viewer.stage.parts.add(contour);
      return contour;
    });
  }

  /** The plane is being dragged: the parts are filled the quick way until it rests. */
  get moving() { return this.steps > STEPS; }

  /** The section has changed from `was` to `now`. Where only its place did, that is a step. */
  step(was, now) {
    clearTimeout(this.timer);
    if (!now.enabled || ['enabled', 'axis', 'flip', 'cap'].some((k) => was[k] !== now[k]) || performance.now() - this.last > REST) this.steps = 0; else this.steps++;
    this.last = performance.now();
    if (this.moving) this.timer = setTimeout(() => { this.steps = 0; this.viewer.dirty.cut = true; this.viewer._invalidate(true); }, REST);
  }

  /**
   * Cut all visible parts anew, after the plane, a part or its look has changed. To find the cut faces takes longer than
   * all the rest of a picture, so while the plane is dragged the graphics card finds them: see `quick`. What is selected,
   * seen through or compared needs the real ones.
   */
  update() {
    const { viewer, outlines, contours } = this, { plane, materials, section } = viewer, { mode } = viewer.display, { theme } = viewer.stage, told = this.unfilled, quick = this.moving && !viewer.comparing, whole = new Set(viewer.selection.parts);
    this.unfilled = false;
    outlines.clear();
    for (const contour of contours) { contour.visible = false; contour.geometry.dispose(); }
    if (!plane) { for (const o of viewer.objects.values()) this.uncap(o); return; }
    const p = new V3(), axis = AXES.indexOf(section.axis), fill = section.cap && mode !== 'wireframe' && mode !== 'xray';
    if (quick) this.sheet.geometry = this.across(axis);
    const made = new Map(); // the cuts through each mesh: a tile that is there many times is cut once
    for (const o of viewer.objects.values()) {
      this.uncap(o);
      const through = viewer._shown(o) && plane.intersectsBox(o.box);
      if (through) {
        const local = plane.clone().applyMatrix4(o.inverse), cuts = made.get(o.part) ?? [];
        let first = cuts.find((c) => c.local.normal.distanceTo(local.normal) < 1e-6 && Math.abs(c.local.constant - local.constant) < 1e-5);
        if (!first) {
          first = { o, local, outline: o.part.bvh.slice(local.normal, -local.constant) };
          made.set(o.part, [...cuts, first]);
        }
        // The first one is taken to its place in the scene, the others from there to theirs.
        const by = o === first.o ? o.mesh.matrixWorld : o.mesh.matrixWorld.clone().multiply(first.o.inverse);
        const line = o === first.o ? first.outline.line : [...first.outline.line];
        for (let i = 0; i < line.length; i += 3) p.fromArray(line, i).applyMatrix4(by).toArray(line, i);
        outlines.set(o, { line, from: first.outline.from });
        // A part that is seen through has no filled face, and an open mesh has no inside to fill.
        const filled = line.length > 0 && fill && o.shown.opacity === 1;
        if (filled && quick && !o.through && !o.part.open && !whole.has(o.id) && !this.hollow.has(o.part)) this.quick(o);
        else if (filled) {
          if (first.face === undefined) first.face = o.part.open ? null : cutFace(first.outline, axis, plane.normal.getComponent(axis) < 0 !== first.o.mirrored);
          if (first.face) {
            this.hollow.delete(o.part);
            o.cap = this.add(o, first.face, materials.cap(mode, o.shown, theme, o.lean, o.pass === 2), o === first.o ? null : by);
          } else {
            this.hollow.add(o.part);
            this.unfilled = true;
          }
        }
      }
      const open = through && !o.cap && !o.quick.length;
      if (o.open !== open) cover(viewer, o, open);
    }
    if (this.unfilled !== told) viewer.toolbar?.sync();
    contours.forEach((contour, pass) => {
      const lines = [...outlines].filter(([o]) => o.pass === pass).map(([, { line }]) => line), count = lines.reduce((n, line) => n + line.length / 6, 0);
      const data = new Float32Array(count * 12);
      let at = 0;
      for (const line of lines) for (let i = 0; i < line.length; i += 6, at += 12) for (let k = 0; k < 6; k++) data[at + k] = line[i + k];
      contour.geometry = segmentQuads(data, count);
      contour.material = materials.lines('cut', theme, 1, true);
      contour.visible = count > 0;
    });
    this.last = performance.now(); // a slow picture does not make the slider rest
  }

  /** Draw something in the section plane that belongs to a part. `at`: its place in the scene. */
  add(o, geometry, material, at = null) {
    const mesh = new THREE.Mesh(geometry, material);
    inPass(mesh, o.pass, false);
    mesh.matrixAutoUpdate = false;
    if (at) mesh.matrix.copy(at);
    mesh.userData.cap = true; // throws no shadow
    this.viewer.stage.parts.add(mesh);
    return mesh;
  }

  /**
   * Have the graphics card fill a part. Where the line of sight meets the section plane inside of a closed body, it goes
   * through an odd number of faces behind it. These are counted in the stencil, and there a sheet over the whole plane
   * is painted. One part after the other, between the faces of all parts and their lines; of two that overlap the first one shows.
   */
  quick(o) {
    const { viewer, sheet } = this, { materials } = viewer, step = 1 / (viewer.objects.size + 1), order = 1 - step * (1 + sheet.many++);
    o.quick = [this.add(o, o.mesh.geometry, materials.count(), o.mesh.matrixWorld), this.add(o, sheet.geometry, materials.cap(viewer.display.mode, o.shown, viewer.stage.theme, o.lean, o.pass === 2, true))];
    o.quick.forEach((mesh, i) => { mesh.frustumCulled = false; mesh.renderOrder = order + i * step / 2; });
  }

  /** The section plane as far as the parts reach. */
  across(axis) {
    const { plane, box } = this.viewer, u = (axis + 1) % 3, v = (axis + 2) % 3, at = plane.coplanarPoint(new V3()), sheet = new THREE.BufferGeometry();
    const corners = [[box.min, box.min], [box.max, box.min], [box.max, box.max], [box.min, box.max]].flatMap(([a, b]) => at.setComponent(u, a.getComponent(u)).setComponent(v, b.getComponent(v)).toArray());
    this.sheet.geometry?.dispose();
    this.sheet.many = 0;
    return sheet.setAttribute('position', new THREE.Float32BufferAttribute(corners, 3)).setIndex([0, 1, 2, 0, 2, 3]);
  }

  /** Take the filling of a part away. */
  uncap(o) {
    this.viewer.stage.parts.remove(...o.quick, ...(o.cap ? [o.cap] : []));
    o.cap?.geometry.dispose();
    o.cap = null;
    o.quick = [];
  }

  /** Forget a part that is taken away. */
  drop(o) {
    this.uncap(o);
    this.outlines.delete(o);
  }

  dispose() {
    clearTimeout(this.timer);
    this.sheet.geometry?.dispose();
    for (const contour of this.contours) contour.geometry.dispose();
  }
}
