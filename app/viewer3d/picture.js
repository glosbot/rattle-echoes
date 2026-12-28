// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// One picture of the viewer: what the stage is told to draw, what is marked in it, and which parts are seen through.
import * as THREE from '../vendor/three/build/three.module.js';

import { lightBehind } from './backdrop.js';
import { materialsOf } from './facelooks.js';
import { shape } from './topology.js';

const SIZE = new THREE.Vector3();
const DRAWN = ['hidden-line', 'wireframe'], NONE = ['xray', 'wireframe'], LIT = ['real', 'shaded', 'shaded-edges']; // the modes that show no colour of a part, those without solid faces, and those with corners that get darker

/** Draw the viewer as it stands. `scene` false: the parts and the view are as they were, only what is marked may have changed. */
export function draw(viewer, scene) {
  viewer._settle();
  if (viewer.dirty.cut) viewer._cutParts();
  if (viewer.dirty.scene) light(viewer);
  if (viewer.materials.cache.size > (viewer.many ?? 64)) tidy(viewer);
  const { stage, materials, navigation: nav, plane, comparing, layers, cutter: { contours }, display: { mode } } = viewer, tall = nav.pixelAt(nav.focus) * nav.height;
  const cell = 10 ** Math.ceil(Math.log10(nav.pixelAt(nav.focus) * 9));
  stage.ground.grid.material.uniforms.cell.value = cell;
  materials.pitch.value = 2 ** Math.round(Math.log2(nav.pixelAt(nav.focus) * 8));
  viewer.corner.setGrid(viewer.grid && stage.ground.grid.visible ? cell : null);
  // From the side that stays, the cut lies behind the parts: lifted, it would show through them.
  const open = !!plane && (nav.projection === 'perspective' ? plane.distanceToPoint(nav.camera.position) : plane.normal.dot(nav.toEye)) < 0;
  for (const contour of contours) if (contour.visible) contour.material.uniforms.lift.value = open ? 4 : 1.6;
  if (materials.fresh) {
    stage.prepare(nav.camera, materials.planes);
    materials.fresh = false;
  }
  stage.render(nav.camera, {
    ...seen(viewer), scene, top: [contours[0]], open, occlusion: LIT.includes(mode), radius: Math.min((viewer.size ?? 100) * 0.16, tall * 0.07),
    compare: comparing && !NONE.includes(mode) ? { ...layers, within: viewer.tolerance } : null,
    ghost: mode !== 'xray' && [...viewer.objects.values()].some((o) => o.pass === 2 && viewer._shown(o)) ? viewer.faint : 0, before: viewer.focus.veil,
  });
  viewer.dirty.scene = false;
  viewer.measure.update();
  viewer.names.update();
  viewer.cube?.update(nav);
  turning(viewer);
}

/** Let the light behind the parts be as they need it that are to be seen; what is only faint or clear does not count. */
function light(viewer) {
  if (DRAWN.includes(viewer.display.mode)) return viewer.stage.backdrop.become(0, viewer.still);
  const parts = [...viewer.objects.values()].filter((o) => !o.through && !viewer._ghosted(o) && viewer._shown(o));
  if (parts.length) viewer.stage.backdrop.become(lightBehind(parts.map((o) => ({ bright: o.bright, area: o.part.box.getSize(SIZE).lengthSq() }))), viewer.still);
}

/** The point that the view turns around, as long as it turns. */
function turning({ pivot, navigation: nav, stage }) {
  pivot.hidden = !nav.pivot;
  if (!nav.pivot) return;
  const p = nav.pivot.clone().project(nav.camera);
  pivot.style.left = `${(p.x + 1) / 2 * stage.width}px`;
  pivot.style.top = `${(1 - p.y) / 2 * stage.height}px`;
}

/** Free the materials of colours and opacities that no part has any more. */
function tidy(viewer) {
  const used = new Set(viewer.cutter.contours.map((contour) => contour.material));
  for (const o of viewer.objects.values()) for (const m of [o.mesh, o.lines, o.hidden, o.cap, ...o.quick]) for (const one of m ? materialsOf(m) : []) used.add(one);
  viewer.materials.sweep(used);
  viewer.many = used.size + 64;
}

/**
 * As `Stage.render` takes it.
 * @returns {{ marks: object[], wires: object[], clear: object[], regions: object[] }}
 */
function seen(viewer) {
  const { selection, measure, objects, display: { mode } } = viewer, marks = [], wires = [], clear = [], regions = [], whole = new Set(selection.parts);
  // Single faces and edges: selected, under the cursor, or taken for a measurement.
  const single = [...[...selection.picked, ...measure.taken()].map((p) => ({ ...p, selected: true })), ...[selection.within, measure.spot?.named].filter((p) => p?.kind).map((p) => ({ ...p, hovered: true }))];
  for (const { object: o, kind, number, selected = false, hovered = false } of single) {
    if (selected) whole.delete(o.id);
    if (!viewer._shown(o) || kind === 'corner') continue;
    const mesh = { geometry: shape(o.part, kind, number), matrixWorld: o.mesh.matrixWorld };
    if (kind === 'edge') wires.push({ mesh, hovered }); else marks.push({ mesh, selected, hovered, cap: false });
  }
  const bodies = (o) => [o.mesh, o.cap].filter(Boolean).map((mesh) => ({ mesh, cap: mesh === o.cap }));
  for (const o of objects.values()) {
    if (!viewer._shown(o)) continue;
    const selected = whole.has(o.id), hovered = selection.named === o || (selection.hovered === o && measure.tool === 'select');
    if (selected || hovered) for (const body of bodies(o)) marks.push({ ...body, selected, hovered });
    if (mode !== 'xray' && o.pass === 0 && o.mesh.visible && o.through) {
      clear.push({ meshes: [o.mesh, o.lines, o.hidden, ...(o.cap ? [o.cap] : [])], cap: o.cap, box: o.box, glass: o.clear, absorbs: materialsOf(o.mesh).some((m) => m.userData.absorbs) });
    }
  }
  for (const { id, box, size } of viewer.regions) {
    const o = objects.get(id);
    if (o && viewer._shown(o)) for (const { mesh, cap } of bodies(o)) regions.push({ mesh, cap, open: o.open || o.part.open, size, toBox: box.clone().multiply(o.scene).multiply(o.inverse).multiply(mesh.matrixWorld) });
  }
  return { marks, wires, clear, regions };
}
