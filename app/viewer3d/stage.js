// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// How the picture is made. The scene is drawn into a multisampled target with depth. A last pass puts background,
// ambient occlusion, tone curve, the other build, the ghosts and the highlight of the hovered and selected parts
// together. A new highlight redraws only the mask and the last pass, so hovering stays fluent on a large scene.
// In the realistic view the parts stand in the light of a room, and a picture that rests is drawn better step by step.
import * as THREE from '../vendor/three/build/three.module.js';
import { RoomEnvironment } from '../vendor/three/examples/jsm/environments/RoomEnvironment.js';

import { Backdrop } from './backdrop.js';
import { ClearParts } from './clear.js';
import { Comparison } from './compare.js';
import { Ground } from './ground.js';
import { RoomLight } from './light.js';
import { Marks } from './marks.js';
import { Occlusion } from './occlusion.js';
import { ALL } from './passes.js';
import { Quad, pass } from './quad.js';
import { COUNT, Rest, spread } from './rest.js';
import { ROOM } from './room.js';
import { studio } from './studio.js';
import { THEMES } from './themes.js';

// How much of the selected and of the hovered parts is seen, from a small copy of the mask. The smallest copy, of
// one point, is no mean on every graphics driver.
const FINAL_VERTEX = /* glsl */`
varying vec2 vUv;
flat varying vec2 lost;
uniform sampler2D tMask;
uniform bool marked;
void main() {
  vUv = uv;
  gl_Position = vec4(position.xy, 0.0, 1.0);
  lost = vec2(0.0);
  if (!marked) return;
  ivec2 size = textureSize(tMask, 0);
  int level = max(0, int(ceil(log2(float(max(size.x, size.y)) / 80.0))));
  vec4 all = vec4(0.0);
  size = textureSize(tMask, level);
  for (int y = 0; y < size.y; y++) for (int x = 0; x < size.x; x++) all += texelFetch(tMask, ivec2(x, y), level);
  lost = 1.0 - smoothstep(0.002, 0.006, all.ba / max(all.rg, 1e-6));
}`;

const FINAL_FRAGMENT = /* glsl */`
varying vec2 vUv;
flat varying vec2 lost; // 1: next to nothing of the selected, the hovered parts is seen
uniform sampler2D tScene;
uniform sampler2D tAO;
uniform sampler2D tMask;
uniform float occlusion;
uniform bool marked;
uniform vec2 texel; // of one CSS pixel
uniform vec3 accent;
uniform vec3 hover;
uniform bool compare;       // two builds over each other
uniform sampler2D tOther, tChange;
uniform vec3 added, removed;
uniform vec2 fade;          // opacity of what only this, only the other build has
uniform float ghost;        // opacity of the ghosts, 0: none
uniform float before;       // of it, where a part lies behind them that is no ghost
uniform sampler2D tGhost, tGhostDepth, tDepth;
// How bright a material looks, between dark and light grey, so that a colour is seen on every material.
float bright(vec3 c) { return mix(0.3, 0.97, sqrt(clamp(dot(c, vec3(0.2126, 0.7152, 0.0722)), 0.0, 1.0))); }
vec3 dyed(vec3 color, float b) { return color * b * b * 1.25 + 0.08 * b * b; }
const vec3 TINT = vec3(0.6, 0.8, 1.0);
// Colours stay as chosen up to 0.76; brighter light rolls off to white.
vec3 tone(vec3 c) {
  float p = max(c.r, max(c.g, c.b));
  if (p < 0.76) return c;
  float q = 1.0 - 0.0576 / (p - 0.52);
  return mix(c * q / p, vec3(q), 1.0 - 1.0 / (0.15 * (p - q) + 1.0));
}
void main() {
  vec4 scene = texture2D(tScene, vUv); // alpha 0 on a cut face: flat, without occlusion
  vec3 c = tone(scene.rgb * mix(1.0, texture2D(tAO, vUv).r, occlusion * scene.a));
  if (compare) {
    vec4 w = vec4(0.0);
    for (int x = -1; x <= 1; x++) for (int y = -1; y <= 1; y++) w += texture2D(tChange, vUv + vec2(x, y) * 0.75 * texel) / 9.0;
    vec3 theirs = tone(texture2D(tOther, vUv).rgb);
    float a = bright(c), b = bright(theirs);
    vec3 mine = mix(c, vec3(a * a), w.b), old = mix(theirs, vec3(b * b), w.a);
    c = mine * max(0.0, 1.0 - w.r - w.g) + mix(old, dyed(added, a), fade.x) * w.r + mix(mine, dyed(removed, b), fade.y) * w.g;
  }
  if (ghost > 0.0) {
    vec4 g = texture2D(tGhost, vUv);
    float z = texture2D(tGhostDepth, vUv).r;
    if (z >= 1.0) for (int i = 0; i < 4; i++) z = min(z, texture2D(tGhostDepth, vUv + vec2(i == 0 ? 1 : i == 1 ? -1 : 0, i == 2 ? 1 : i == 3 ? -1 : 0) * texel).r);
    float solid = texture2D(tDepth, vUv).r;
    if (g.a > 0.0 && z <= solid) c = mix(c, tone(g.rgb / g.a), min(1.0, ghost * g.a) * (solid < 1.0 ? before : 1.0));
  }
  if (marked) {
    vec4 m = texture2D(tMask, vUv); // selected, hovered; the same where the part is not hidden
    vec4 near = vec4(0.0), both = vec4(0.0);
    for (int i = 0; i < 6; i++) {
      float a = float(i) * 0.5235988;
      vec2 o = vec2(cos(a), sin(a)) * texel * 1.75;
      vec4 p = texture2D(tMask, vUv + o), q = texture2D(tMask, vUv - o);
      near = max(near, max(p, q));
      both = max(both, min(p, q));
    }
    m = max(m, both); // a gap of one pixel, as the depth has along an edge, is no border
    // One light tint for every material, mixed as the eye sees it, so that the material stays readable.
    c = mix(sqrt(max(c, 0.0)), TINT, max(0.32 * m.b, 0.16 * m.a));
    c *= c;
    // The outline goes around what is seen of the parts. When next to nothing of them is seen, a faint one
    // shows where they are; beside a seen part it would read as stray lines.
    vec2 line = max(max(vec2(0.0), near.ba - m.ba), 0.3 * lost * max(vec2(0.0), near.rg - m.rg));
    c = mix(c, hover, 0.9 * line.g * (1.0 - m.r));
    c = mix(c, accent, line.r);
  }
  gl_FragColor = vec4(c, 1.0);
  #include <colorspace_fragment>
  // Half a step of brightness up or down from pixel to pixel, or a slow change of light shows in bands.
  gl_FragColor.rgb += (fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))) - 0.5) / 255.0;
}`;

export class Stage {
  /**
   * @param {object} lineUniforms size of the picture and of a pixel, for the line materials
   * @param {{ value: THREE.Texture }} path gets the way of the light through the clear parts
   */
  constructor(host, lineUniforms, path) {
    this.lineUniforms = lineUniforms;
    const r = this.renderer = new THREE.WebGLRenderer({ antialias: false, alpha: false, stencil: true, powerPreference: 'high-performance' });
    r.localClippingEnabled = true;
    r.autoClear = false;
    r.info.autoReset = false;
    r.transmissionResolutionScale = 1;
    host.append(r.domElement);

    const scene = this.scene = new THREE.Scene();
    this.plain = {}; // see `environment` and `studio`
    // Two lights that move with the viewer, so a face never turns into a flat silhouette.
    this.key = new THREE.DirectionalLight(0xffffff, 1.45);
    this.fill = new THREE.DirectionalLight(0xe9f1ff, 0.4);
    for (const light of [this.key, this.fill]) light.layers.enableAll();
    scene.add(this.key, this.key.target, this.fill, this.fill.target);
    this.room = new RoomLight(r, scene); // the light of the realistic view
    this.parts = new THREE.Group();
    scene.add(this.parts);
    this.backdrop = new Backdrop();
    scene.background = this.backdrop.texture;

    this.target = picture();
    this.solid = shape();
    this.ghosts = null; // the picture of the ghosts and the comparison are made when they are first needed
    this.comparison = null;
    this.quad = new Quad(r);
    this.primer = new THREE.Mesh(new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute(9, 3)), new THREE.MeshBasicMaterial({ colorWrite: false, depthWrite: false })); // see `prepare`
    this.primer.frustumCulled = false;
    this.primer.layers.enableAll();
    this.ground = new Ground(r, this.quad, scene, this.parts, this.room.uniforms);
    this.clear = new ClearParts(r, scene, this.parts, this.target, this.solid, path);
    this.occlusion = new Occlusion(this.quad, this.target.depthTexture);
    this.rest = new Rest(this.quad, this.target.texture, this.target.depthTexture, this.occlusion.texture);
    this.marks = new Marks(r, lineUniforms);
    this.last = pass(FINAL_FRAGMENT, {
      tScene: { value: this.target.texture }, tAO: { value: this.occlusion.texture }, tMask: { value: this.marks.mask.texture }, tDepth: { value: this.target.depthTexture },
      occlusion: { value: 1 }, marked: { value: false }, texel: { value: new THREE.Vector2() }, accent: { value: new THREE.Color() }, hover: { value: new THREE.Color() },
      compare: { value: false }, tOther: { value: null }, tChange: { value: null }, added: { value: new THREE.Color() }, removed: { value: new THREE.Color() }, fade: { value: new THREE.Vector2() },
      ghost: { value: 0 }, before: { value: 1 }, tGhost: { value: null }, tGhostDepth: { value: null },
    }, FINAL_VERTEX);
    this.setLook('light', true);
  }

  /** What the parts mirror outside the realistic view. It is made when it is first needed, as most never see that view. */
  get environment() {
    if (!this.plain.environment) {
      const pmrem = new THREE.PMREMGenerator(this.renderer), room = new RoomEnvironment();
      this.plain.environment = pmrem.fromScene(room, 0.04);
      pmrem.dispose();
      room.dispose();
    }
    return this.plain.environment;
  }

  /** What polished metals mirror there instead. */
  get studio() { return (this.plain.studio ??= studio(this.renderer)); }

  /** The colours around the parts, and their light: that of the room, or lights that move with the viewer. */
  setLook(name, real) {
    const t = this.theme = THEMES[name], { scene } = this;
    this.look = name;
    this.real = real;
    this.room.go(ROOM);
    this.room.show(real);
    this.key.visible = this.fill.visible = !real;
    scene.environment = (real ? this.room.environment : this.environment).texture;
    // The room of the other views stands on Z, tilted: its lamp must not mirror in flat faces seen from the top.
    scene.environmentRotation.set(...(real ? [0, 0, 0] : [Math.PI / 2 - 0.3, -0.3, 0]));
    scene.environmentIntensity = real ? 1 : 0.5;
    this.setBackdrop();
    this.last.uniforms.accent.value.set(t.accent);
    this.last.uniforms.hover.value.set(t.hover);
    this.marks.setTheme(t);
    this.ground.setTheme(t);
  }

  /** What is behind the parts: the colours of the look, or one `grey` everywhere, as a value of the file from 0 to 0.88. */
  setBackdrop(grey = null) {
    const { theme: t } = this, plain = new THREE.Color().setRGB(grey, grey, grey, THREE.SRGBColorSpace);
    this.backdrop.set(grey !== null ? [plain, plain, null] : this.real ? t.room : t.plain);
  }

  /** Cut the shadow and the highlight at the section plane too. */
  setPlane(plane) {
    this.marks.setPlane(plane);
    this.ground.setPlane(plane);
  }

  /** @param {number} ratio pixels of the screen per pixel of the page */
  resize(width, height, ratio) {
    Object.assign(this, { width, height, ratio });
    this.renderer.setPixelRatio(ratio);
    this.renderer.setSize(width, height, false);
    const w = Math.floor(width * ratio), h = Math.floor(height * ratio);
    for (const target of [this.target, this.solid, this.ghosts]) target?.setSize(w, h);
    for (const part of [this.occlusion, this.marks, this.clear, this.comparison, this.rest]) part?.resize(w, h);
    this.last.uniforms.texel.value.set(1 / width, 1 / height);
    this.lineUniforms.resolution.value.set(width, height);
  }

  /** The other build, and what differs between both. */
  _compare(camera, clear, { main, other, within }) {
    if (!this.comparison) {
      this.comparison = new Comparison(this.renderer, this.quad, this.scene, { picture, shape, pixel: this.lineUniforms.pixel });
      this.comparison.resize(this.target.width, this.target.height);
    }
    const { comparison, ground } = this, f = this.last.uniforms;
    comparison.draw(camera, [...clear.flatMap(({ meshes }) => meshes), ground.grid, ground.shadow], within);
    f.tOther.value = comparison.other.texture;
    f.tChange.value = comparison.change.texture;
    f.added.value.set(main.color);
    f.removed.value.set(other.color);
    f.fade.value.set(main.opacity, other.opacity);
  }

  /** The ghosts as if they were solid, on nothing. */
  _ghosts(camera) {
    if (!this.ghosts) (this.ghosts = picture()).setSize(this.target.width, this.target.height);
    const { renderer: r, scene, ghosts, last } = this;
    scene.background = null;
    camera.layers.mask = ALL[2];
    r.setClearColor(0x000000, 0);
    r.setRenderTarget(ghosts);
    r.clear();
    r.render(scene, camera);
    r.setClearColor(0x000000, 1);
    scene.background = this.backdrop.texture;
    last.uniforms.tGhost.value = ghosts.texture;
    last.uniforms.tGhostDepth.value = ghosts.depthTexture;
  }

  /**
   * Make the programs of new materials before they are drawn. The graphics driver makes them at the same time then; each
   * at its first use would take several times as long, with the page standing still.
   * @param {THREE.Plane[]} planes the section plane, or none: with it the programs are others
   */
  prepare(camera, planes) {
    const { renderer: r, scene, parts } = this;
    r.setRenderTarget(this.target);
    // Three.js prepares for as many planes as the last thing it drew was cut by.
    this.primer.material.clippingPlanes = planes;
    r.render(this.primer, camera);
    r.compile(parts, camera, scene);
  }

  /** Make the programs that every picture needs, before there is a part. `part`: any one. */
  warm(camera, part) {
    const { renderer: r, scene, marks, ground, room, rest, target } = this, shape = (material) => new THREE.Mesh(part.geometry, material);
    marks.prepare(camera, part);
    ground.prepare(camera, part.geometry, target);
    r.setRenderTarget(rest.target);
    r.compile(shape(room.caster), camera, scene); // the program of a shadow counts the lights too
    for (const material of [rest.seed, rest.copy]) r.compile(shape(material), camera);
  }

  /**
   * @param {THREE.Camera} camera
   * @param {{ scene: boolean, clear: { meshes, cap, box, absorbs: boolean }[], top: THREE.Mesh[], occlusion: boolean, radius: number, marks: { mesh, selected, hovered, cap: boolean }[], wires: { mesh, hovered }[], open: boolean,
   *   compare: { main: { color, opacity }, other: { color, opacity }, within: number } | null, ghost: number, before: number, regions: { mesh, cap: boolean, open: boolean, toBox, size }[] }} what
   *   scene: draw the parts again, or only the highlight; clear: parts that are seen through, `absorbs` when the way through them counts; top: drawn
   *   after them; wires: single edges to highlight; radius: reach of the occlusion in mm; open: the cut faces are turned to the viewer;
   *   compare: draw the other build over this one; ghost: opacity of the ghosts, 0 when there are none; before: times
   *   that where another part lies behind them; regions: places on parts to mark
   */
  render(camera, { scene, clear, top, occlusion, radius, marks, wires, open, compare = null, ghost = 0, before = 1, regions = [] }) {
    const { renderer: r, last: { uniforms: f } } = this;
    r.info.reset();
    if (scene) {
      this.lineUniforms.pixel.value = 2 / (camera.projectionMatrix.elements[5] * this.height);
      const e = camera.matrixWorld.elements;
      const place = (light, x, y, z) => light.position.set(e[0] * x + e[4] * y + e[8] * z, e[1] * x + e[5] * y + e[9] * z, e[2] * x + e[6] * y + e[10] * z);
      place(this.key, -0.55, 0.9, 1);
      place(this.fill, 0.9, -0.1, 0.6);
      this.rest.drop();
      if (this.real) this.room.moving();
      this._parts(camera, clear, top, open);
      if (compare) this._compare(camera, clear, compare);
      if (ghost) this._ghosts(camera);
      camera.layers.mask = 1;
      if (occlusion) this.occlusion.draw(camera, radius);
      f.compare.value = !!compare;
      f.occlusion.value = occlusion ? 1 : 0;
      f.tScene.value = this.target.texture;
    }
    this.shown = { camera, clear, top, open, compare, ghost, before, marks, wires, regions };
    this._finish();
  }

  /** Draw this build. */
  _parts(camera, clear, top, open) {
    const { renderer: r, target, ground } = this;
    r.setClearColor(0x000000, 1);
    r.setRenderTarget(target);
    r.clear();
    camera.layers.mask = ALL[0];
    this.depth = target.depthTexture; // of what is solid
    if (clear.length) this.depth = this.clear.draw(camera, clear, top, [ground.shadow, ground.floor, ground.grid], open); else r.render(this.scene, camera);
    camera.layers.mask = 1;
  }

  /**
   * Draw the resting picture of the realistic view one step better. The caller sees to it that nothing has changed since `render`.
   * @param {boolean} now false: only ask
   * @returns {boolean} whether there is more to do; in other views there never is
   */
  refine(now = true) {
    const { rest, room } = this, { camera, clear, top, open, compare } = this.shown;
    if (!this.real || compare || rest.count === COUNT) return false;
    if (!now) return true;
    if (!rest.count) rest.begin();
    const [a, b] = spread(rest.count), e = camera.projectionMatrix.elements, was = [...e], last = rest.count === COUNT - 1;
    // Moved by a part of a pixel, but not the last one: its depth stays for the highlight.
    if (!last) for (const [k, by] of [[0, (a - 0.5) * 2 / this.target.width], [1, (b - 0.5) * 2 / this.target.height]]) for (let c = 0; c < 4; c++) e[c * 4 + k] += by * was[c * 4 + 3];
    room.still(a, b, rest.count);
    this._parts(camera, clear, top, open);
    camera.projectionMatrix.fromArray(was);
    rest.add(camera, this.ratio);
    this.last.uniforms.tScene.value = rest.texture;
    this._finish();
    return !last;
  }

  /** Put the picture together. */
  _finish() {
    const { last: { uniforms: f }, theme: t } = this, { camera, open, compare, ghost, before, marks, wires, regions } = this.shown;
    const depth = compare ? this.comparison.change.depthTexture : this.depth;
    f.ghost.value = ghost < 1 ? ghost * (t.ghost + (1 - t.ghost) * this.backdrop.glow) : 1;
    f.before.value = before;
    f.marked.value = marks.length > 0;
    if (marks.length) this.marks.drawMask(camera, marks, depth, open);
    this.quad.draw(this.last, null);
    this.marks.drawOver(camera, regions, wires, depth);
  }

  dispose() {
    for (const target of [this.target, this.solid, this.ghosts]) { target?.dispose(); target?.depthTexture.dispose(); }
    for (const thing of [...Object.values(this.plain), this.backdrop, this.ground, this.clear, this.occlusion, this.rest, this.room, this.marks, this.comparison, this.last, this.quad]) thing?.dispose();
    this.primer.geometry.dispose();
    this.primer.material.dispose();
    this.renderer.dispose();
    this.renderer.forceContextLoss();
    this.renderer.domElement.remove();
  }
}

/** A target for a picture of the parts, with smooth edges, a stencil and a depth that can be read. */
function picture() {
  const target = new THREE.WebGLRenderTarget(4, 4, { type: THREE.HalfFloatType, samples: 4, stencilBuffer: true, resolveStencilBuffer: false, depthTexture: new THREE.DepthTexture(4, 4, THREE.UnsignedInt248Type) });
  target.depthTexture.format = THREE.DepthStencilFormat;
  return target;
}

/** A target for shapes alone: only its depth is read. */
function shape() { return new THREE.WebGLRenderTarget(4, 4, { depthTexture: new THREE.DepthTexture(4, 4, THREE.UnsignedIntType) }); }
