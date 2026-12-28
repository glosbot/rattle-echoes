// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// What a part wears: the materials of its faces and lines, from its look, the display mode, the comparison and the ghosts.
import * as THREE from '../vendor/three/build/three.module.js';

import { BLACK } from './backdrop.js';
import { DEFAULT_APPEARANCE } from './materials.js';
import { inPass } from './passes.js';

const PLAIN = { coat: 0, sheen: 0, anisotropy: 0, absorption: null, emission: null, layers: null, pattern: null };
const GHOST = { color: '#a4a8ae', part: 0.55, clear: 0.35 }; // in the realistic view: the grey that is mixed into a ghost, or a black one shows no form; and the opacity of a clear one

/** The look with this name on a part, as it is drawn now. `stated`: what the scene says about it. */
function drawn(viewer, o, name, stated) {
  const { comparing } = viewer, { mode } = viewer.display, ghost = viewer._ghosted(o), flat = mode === 'xray' || mode === 'wireframe';
  const look = { ...DEFAULT_APPEARANCE, ...stated, ...viewer.looks.get(name), ...viewer.appearances[name] };
  if (o.color) Object.assign(look, { color: o.color, absorption: null, emission: null, pattern: look.pattern && { ...look.pattern, darkColour: undefined } }); // a colour that is asked for is the one that is seen
  look.opacity *= viewer._opacity(o) * o.designed;
  // Two builds are compared by their shapes, so clear plastic counts as a shape too, and no pattern distracts. Without
  // faces there is nothing to compare: then each build has its colour.
  if (comparing || ghost) Object.assign(look, PLAIN);
  if (comparing) Object.assign(look, { transmission: 0, opacity: viewer._opacity(o) }, flat && { color: viewer.layers[o.layer].color });
  if (!ghost) return look;
  if (mode === 'xray') return Object.assign(look, { opacity: look.opacity * viewer.faint });
  // A ghost is drawn solid in a pass of its own, and that picture faintly over the others. What is clear by itself hides
  // no other ghost in the realistic view.
  const within = mode === 'real' && (look.transmission > 0 || look.opacity < 1);
  Object.assign(look, { transmission: 0, opacity: within ? GHOST.clear : 1 });
  if (mode === 'real') look.color = `#${new THREE.Color(look.color).lerp(new THREE.Color(GHOST.color), GHOST.part).getHexString()}`;
  return look;
}

/** How much of the light a colour gives back, as the eye sees it: 1 is white. */
function brightness(colour) { const { r, g, b } = new THREE.Color(colour); return 0.2126 * r + 0.7152 * g + 0.0722 * b; }

/** Whether one sees sharply through it. Then only its outline says that it is there. */
const sheer = ({ transmission, roughness }) => transmission >= 0.9 && roughness < 0.2;

/** Give a part the materials of its appearance and of the display mode. When it is cut, the cutter changes that of its faces. */
export function dress(viewer, o) {
  const { materials, comparing } = viewer, { mode } = viewer.display, { theme } = viewer.stage, flat = mode === 'xray' || mode === 'wireframe', ghost = viewer._ghosted(o), own = viewer.layers[o.layer].color;
  const look = o.shown = drawn(viewer, o, o.material, o.look);
  // Those of single faces, one per group of the geometry. A face whose look nobody knows looks as its part.
  o.worn = [look, ...o.part.looks.map((name) => (o.faceLooks.has(name) || viewer.looks.has(name) ? drawn(viewer, o, name, o.faceLooks.get(name)) : look))];
  o.bright = brightness(look.color);
  o.lines.renderOrder = 1; // of a part that is seen through the stage sets it anew
  o.hidden.renderOrder = 2;
  o.mesh.renderOrder = 0;
  o.pass = ghost && mode !== 'xray' ? 2 : comparing && !flat && o.layer === 'other' ? 1 : 0;
  inPass(o.mesh, o.pass, false);
  inPass(o.lines, o.pass, true);
  inPass(o.hidden, o.pass, true);
  // The front edges of a clear part are drawn over it, those at its back weaker through it. On paper it is solid.
  const isClear = ({ transmission }) => transmission > 0 && mode !== 'hidden-line', shown = viewer._shown(o), clear = o.clear = o.worn.some(isClear), through = clear && mode === 'shaded-edges';
  const rim = !!theme.rim && mode === 'real' && o.pass === 0 && o.worn.some(sheer);
  o.through = clear || o.worn.some(({ opacity }) => opacity < 1); // it shows what is behind it, somewhere
  o.mesh.visible = shown && mode !== 'wireframe';
  o.mesh.userData.clear = mode === 'xray' || isClear(look) || look.opacity < 0.5; // throws no shadow
  o.mesh.castShadow = o.pass === 0 && !o.mesh.userData.clear;
  o.mesh.receiveShadow = true;
  o.lines.visible = shown && mode !== 'shaded' && (mode !== 'real' || o.pass === 2 || rim); // without lines the outer form of a ghost could hardly be read
  o.hidden.visible = shown && (mode === 'hidden-line' || through);
  cover(viewer, o, false);
  const colour = comparing && flat && !ghost ? own : mode === 'shaded-edges' && o.bright < BLACK ? theme.pale : null; // of the lines, when it is not that of all
  o.lines.material = rim ? materials.lines('rim', theme, 1, true, true) : materials.lines(mode === 'real' ? 'faint' : mode === 'shaded-edges' ? 'edge' : 'line', theme, mode === 'xray' ? look.opacity * 0.55 : look.opacity, through, clear, colour);
  o.hidden.material = materials.lines(through ? 'back' : 'hidden', theme, 1, false, clear);
}

/** The materials of the faces alone. `cut`: the section plane goes through the part and no cut face closes it, so its inside is seen, as that of a skin always is. */
export function cover(viewer, o, cut) {
  o.open = cut;
  const open = cut || o.part.open; // through a clear face the other faces are seen from within, too
  const all = o.worn.map((look) => viewer.materials.surface(viewer.display.mode, look, viewer.stage.theme, open || (o.clear && !look.transmission), o.part));
  o.mesh.material = all.every((m) => m === all[0]) ? all[0] : all;
}
