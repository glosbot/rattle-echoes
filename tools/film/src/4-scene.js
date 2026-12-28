// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

// The picture: all parts in one mesh, moved by a texture with their places; the drawing as thick lines; light, shadow and night.

const PAPER = [0.110, 0.133, 0.161];
const PATTERN = {
  lumber: 1, 'treated lumber': 1, 'oak floor': 1, cedar: 1, walnut: 1, 'front door': 1, bark: 1, osb: 2, shingle: 3, concrete: 4, 'stone cap': 4, paver: 4, soil: 5,
  gravel: 5, stone: 6, insulation: 7, 'sofa cloth': 8, linen: 8, blanket: 8, 'navy cloth': 8, rug: 9, lawn: 10, leaves: 11, quartz: 12, 'roof membrane': 13,
  'stainless steel': 14, steel: 14, lamp: 15, ember: 16, siding: 17, tile: 18, 'slate tile': 18,
  // Only in a story that names them in LOOKS
  timber: 19, char: 20, rust: 21, canvas: 22,
  wood: 1, ground: 25, tyre: 13, 'woven cloth': 8, carpet: 8, headlight: 15, 'tail light': 15, paint: 23, 'roof paint': 23, 'piano black': 23, screen: 24,
};
/** Headlights and other lamps with a direction: SITE.beams of the story, explained in the README. */
const BEAMS = SITE.beams ?? [];
/** How much one part may differ from the next of the same material. */
const VARIETY = { lumber: 0.22, 'treated lumber': 0.15, 'oak floor': 0.3, cedar: 0.3, osb: 0.12, stone: 0.62, shingle: 0.2, paver: 0.2, leaves: 0.2, tile: 0.06, 'slate tile': 0.16 };

const PLACE = `
  attribute vec2 kind;
  uniform highp sampler2D uState;
  vec4 r0, r1, r2, r3;
  void fetch() {
    int i = int(kind.x + 0.5) * 4;
    ivec2 at = ivec2(i % 512, i / 512);
    r0 = texelFetch(uState, at, 0); r1 = texelFetch(uState, at + ivec2(1, 0), 0);
    r2 = texelFetch(uState, at + ivec2(2, 0), 0); r3 = texelFetch(uState, at + ivec2(3, 0), 0);
  }
  vec3 placed(vec3 p) { vec4 q = vec4(p, 1.0); return vec3(dot(r0, q), dot(r1, q), dot(r2, q)); }
`;

const NOISE = `
  float dice(vec3 p) { p = fract(p * 0.1031); p += dot(p, p.zyx + 31.32); return fract((p.x + p.y) * p.z); }
  float cloud(vec3 p) {
    vec3 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
    return mix(mix(mix(dice(i), dice(i + vec3(1,0,0)), f.x), mix(dice(i + vec3(0,1,0)), dice(i + vec3(1,1,0)), f.x), f.y),
               mix(mix(dice(i + vec3(0,0,1)), dice(i + vec3(1,0,1)), f.x), mix(dice(i + vec3(0,1,1)), dice(i + vec3(1,1,1)), f.x), f.y), f.z);
  }
  float clouds(vec3 p) { return cloud(p) * 0.52 + cloud(p * 2.03 + 7.1) * 0.27 + cloud(p * 4.1 + 3.7) * 0.14 + cloud(p * 8.3) * 0.07; }
`;

const SURFACE = `
  flat varying vec4 vColor; flat varying vec4 vFeel; flat varying vec4 vPart; flat varying float vGrain;
  varying vec3 vHome; varying vec3 vHomeN;
  #ifdef WORN
    flat varying vec4 vHard; flat varying vec3 vAlong, vWide; uniform vec4 uDust;
  #endif
  uniform float uWipe, uNight, uSpread, uDim; uniform vec3 uAir;
  uniform vec4 uRooms[ROOMS]; uniform vec4 uBulbs[ROOMS]; uniform vec4 uPanes[PANES]; uniform vec4 uPaneN[PANES]; uniform vec4 uPorch[LAMPS];${BEAMS.length ? ` uniform vec4 uBeams[${BEAMS.length * 3}];` : ''}
  ${NOISE}
  float feature, rise, glow;
  /** Fine patterns fade before they are smaller than a pixel. */
  float seen(float often) { return clamp(1.3 - 2.2 * often * length(fwidth(vHome)), 0.0, 1.0); }
  vec3 paint(vec3 c) {
    int kind = int(vFeel.z + 0.5);
    float seed = vPart.w;
    vec3 p = vHome, g = vGrain < 0.5 ? p.xyz : vGrain < 1.5 ? p.yzx : p.zxy;
    #ifdef WORN
      if (vGrain > 2.5) g = vec3(dot(p, vAlong), dot(p, vWide), dot(p, cross(vAlong, vWide)));
    #endif
    vec3 off = vec3(seed * 37.0, seed * 91.0, seed * 13.0);
    rise = 0.0; glow = 0.0; feature = vFeel.y;
    c *= 1.0 + (seed - 0.5) * vFeel.w;
    if (kind == 1) {
      float ring = cloud(vec3(g.x * 1.1, g.yz * 24.0) + off), fine = cloud(vec3(g.x * 7.0, g.yz * 170.0) + off);
      c *= 0.76 + 0.4 * ring + 0.26 * (fine - 0.5) * seen(170.0);
      rise = ring * 0.0012; feature += 0.12 * (ring - 0.5);
    } else if (kind == 2) {
      float a = cloud(p * vec3(34.0, 34.0, 34.0) + off), b = cloud(p.yzx * vec3(60.0, 19.0, 44.0) + off);
      c *= 0.72 + 0.36 * a * seen(34.0) + 0.28 * step(0.55, b) + 0.1 * cloud(p * 3.0);
    } else if (kind == 3) {
      float along = vGrain < 0.5 ? p.x : p.y, row = floor(p.z / 0.083);
      float tab = along / 0.31 + fract(row * 0.37) * 3.0, one = dice(vec3(floor(tab), row, 3.0));
      c *= 0.62 + 0.75 * one; c = mix(c, c * vec3(1.12, 1.0, 0.86), step(0.7, fract(one * 7.0)));
      c *= 0.8 + 0.42 * cloud(p * 230.0) * seen(230.0) + 0.2 * cloud(p * 1.4);
      c *= mix(1.0, 0.45, (1.0 - smoothstep(0.0, 0.05, min(fract(tab), 1.0 - fract(tab)))) * seen(20.0));
    } else if (kind == 4) { float a = clouds(p * 3.2 + off); c *= 0.8 + 0.42 * a - 0.12 * step(0.86, cloud(p * 120.0)) * seen(120.0); rise = a * 0.002; }
    else if (kind == 5) { float a = clouds(p * 26.0); c *= 0.6 + 0.85 * a; rise = a * 0.012 * seen(26.0); }
    else if (kind == 6) {
      float a = clouds(p * 7.0 + off), b = cloud(p * 46.0 + off);
      c = mix(c, c * mix(vec3(1.22, 1.06, 0.86), vec3(0.82, 0.93, 1.06), fract(seed * 9.7)), 0.75);
      c *= 0.62 + 0.62 * a + 0.2 * (b - 0.5) * seen(46.0); rise = a * 0.02 + b * 0.002;
    } else if (kind == 7) { float a = clouds(p * 22.0); c *= 0.72 + 0.5 * a; rise = a * 0.02; }
    else if (kind == 8) { float w = sin(p.x * 900.0) * sin(p.y * 900.0 + p.z * 900.0) * seen(200.0); c *= 0.9 + 0.2 * clouds(p * 6.0) + 0.1 * w; }
    else if (kind == 9) {
      float band = abs(fract(p.y / 0.42) - 0.5) * 2.0, line = smoothstep(0.62, 0.66, band) - smoothstep(0.78, 0.82, band);
      c = mix(c, c * vec3(0.42, 0.5, 0.6), line * 0.8); c *= 0.9 + 0.2 * cloud(p * 60.0) * seen(60.0);
    } else if (kind == 10) {
      float a = clouds(p * 0.55), b = clouds(p * 5.0), blade = cloud(vec3(p.xy * 95.0, 1.0));
      c = mix(c * vec3(0.72, 0.86, 0.6), c * vec3(1.18, 1.1, 1.0), a); c *= 0.66 + 0.5 * b + 0.42 * (blade - 0.5) * seen(95.0); rise = b * 0.02 + blade * 0.008 * seen(95.0);
    } else if (kind == 11) { float a = clouds(p * 7.5 + off), b = cloud(p * 34.0); c *= 0.5 + 0.85 * a + 0.4 * (b - 0.5) * seen(34.0); rise = a * 0.16 + b * 0.02 * seen(34.0); }
    else if (kind == 12) { float v = abs(clouds(p * 2.4 + 5.0) - 0.47); c *= 1.0 - 0.32 * (1.0 - smoothstep(0.0, 0.03, v)); }
    else if (kind == 13) { c *= 0.85 + 0.3 * cloud(p * 180.0) * seen(180.0); }
    else if (kind == 14) { c *= 0.92 + 0.16 * cloud(vec3(p.xy * 6.0, p.z * 260.0)) * seen(260.0); }
    else if (kind == 15) glow = mix(0.12, 1.0, uNight) * 3.4;
    else if (kind == 16) glow = 1.6 + 1.4 * cloud(p * 22.0);
    else if (kind == 17) { c *= 0.95 + 0.08 * cloud(vec3(p.xy * 40.0, p.z * 1.4)); }
    else if (kind == 18) { c *= 0.93 + 0.12 * clouds(p * 4.0 + off); }
    else if (kind == 24) glow = 0.4 + 1.6 * uNight;
    else if (kind == 25) {
      float a = clouds(p * 0.7), b = clouds(p * 6.0), grain = cloud(p * 42.0), fine = cloud(p * 130.0), pebble = smoothstep(0.66, 0.9, cloud(p * 27.0 + 3.0)) * seen(27.0);
      c *= mix(vec3(0.8, 0.79, 0.77), vec3(1.14, 1.1, 1.04), a) * (0.55 + 0.5 * b + 0.5 * grain * seen(42.0) + 0.3 * (fine - 0.5) * seen(130.0));
      c *= 1.0 + 0.45 * pebble; rise = b * 0.016 + grain * 0.004 * seen(42.0) + pebble * 0.005;
    }
    #ifdef WORN
    else if (kind == 19) {
      // A stain is two colours, of the soft and of the hard wood; the sun turns both grey in bands along the grain
      float other = fract(seed * 91.7), band = cloud(vec3(g.x * 0.9, g.yz * 17.0) + off), ring = cloud(vec3(g.x * 1.7, g.yz * 62.0) + off), fine = cloud(vec3(g.x * 8.0, g.yz * 230.0) + off);
      float hard = clamp(0.12 + 0.5 * band + 0.9 * (ring - 0.4) * seen(62.0) + 0.5 * (fine - 0.5) * seen(230.0), 0.0, 1.0);
      c = mix(c, vHard.rgb * (1.0 + (seed - 0.5) * vFeel.w), hard) * (0.86 + 0.28 * cloud(vec3(g.x * 2.6, g.yz * 9.0) + off));
      c *= mix(vec3(1.05, 1.0, 0.92), vec3(0.96, 1.0, 1.06), other);
      float grey = vHard.a * smoothstep(0.15, 0.75, cloud(vec3(g.x * 1.6, g.yz * 26.0) + off + 5.0) * 0.7 + 0.45 * fract(seed * 517.3) + 0.12);
      c = mix(c, vec3(1.03, 1.0, 0.93) * (dot(c, vec3(0.3, 0.55, 0.15)) * 1.12 + 0.025), grey);
      rise = (hard - 0.4) * 0.0011 * seen(62.0); feature += 0.08 * (0.5 - hard);
    } else if (kind == 20) {
      float block = cloud(vec3(g.x * 24.0, g.yz * 62.0) + off);
      c = mix(c, vHard.rgb, 0.3 + 0.6 * cloud(vec3(g.x * 5.0, g.yz * 22.0) + off)) * (1.0 - 0.5 * smoothstep(0.62, 0.8, block) * seen(62.0)); rise = -block * 0.0012 * seen(62.0);
    } else if (kind == 21) {
      float eaten = smoothstep(0.36, 0.62, clouds(p * 7.0 + off) + 0.1 * (cloud(p * 90.0) - 0.5) * seen(90.0));
      c = mix(vHard.rgb, c * (0.75 + 0.5 * cloud(p * 40.0)), eaten); feature = mix(feature, 0.98, eaten);
    } else if (kind == 22) { c = mix(c, vHard.rgb, 0.8 * smoothstep(0.35, 0.8, clouds(p * 4.0 + off))) * (0.94 + 0.12 * cloud(p * vec3(300.0, 300.0, 60.0)) * seen(300.0)); }
    if (uDust.a > 0.0 && glow == 0.0) {
      // Dust lies on all that faces up, and is blown against what stands near the ground
      vec3 n = normalize(vHomeN);
      float drift = cloud(p * 2.4) * 0.6 + cloud(p * 10.5) * 0.4, lies = smoothstep(0.35, 0.95, n.z) * (0.2 + 0.75 * smoothstep(0.3, 0.72, drift)), blown = exp(-max(p.z, 0.0) / 0.21) * (0.25 + 0.8 * drift);
      float dust = uDust.a * clamp(max(lies * 0.72, blown * 0.85) + 0.1 * drift, 0.0, 0.86);
      c = mix(c, uDust.rgb, dust); feature = mix(feature, 1.0, dust); rise *= 1.0 - 0.8 * dust;
    }
    #endif
    return c;
  }
  vec3 bent(vec3 n, float h, vec3 eye) {
    vec3 px = dFdx(-eye), py = dFdy(-eye), r1 = cross(py, n), r2 = cross(n, px);
    float d = dot(px, r1);
    vec3 b = abs(d) * n - sign(d) * (dFdx(h) * r1 + dFdy(h) * r2);
    return dot(b, b) < 1e-20 ? n : normalize(b);
  }
  /** The warm light of the lamps: in a room from its lamp, outside from the windows and the porch. */
  vec3 warmth() {
    vec3 n = normalize(vHomeN), q = vHome + n * 0.03;
    float all = 0.0;
    if (q.z > ${(SITE.floor ?? -0.03).toFixed(3)} && q.z < HEIGHT + 0.03) for (int i = 0; i < ROOMS; i++) {
      vec4 r = uRooms[i];
      if (q.x < r.x || q.y < r.y || q.x > r.z || q.y > r.w) continue;
      vec3 l = uBulbs[i].xyz - q; float d2 = dot(l, l);
      all += uBulbs[i].w * (0.16 + 1.5 * max(dot(n, l) / sqrt(d2), 0.0) / (d2 * 0.55 + 0.55));
    }
    for (int i = 0; i < PANES; i++) {
      if (uPaneN[i].w <= 0.0) continue;
      vec3 l = uPanes[i].xyz - q; float d2 = dot(l, l), d = sqrt(d2);
      float front = -dot(l, uPaneN[i].xyz) / d;
      if (front > 0.0) all += uPaneN[i].w * uPanes[i].w * front * max(dot(n, l) / d, 0.0) / (d2 + 0.5) * 0.8;
    }
    for (int i = 0; i < LAMPS; i++) { vec3 l = uPorch[i].xyz - q; float d2 = dot(l, l); if (q.y < FRONT) all += uPorch[i].w * max(dot(n, l) / sqrt(d2), 0.06) / (d2 + 0.12) * 0.6; }
    ${BEAMS.length ? `vec3 far = vec3(0.0);
    for (int i = 0; i < ${BEAMS.length}; i++) {
      vec3 l = uBeams[i * 3].xyz - q; float d2 = dot(l, l), d = sqrt(d2);
      far += uBeams[i * 3 + 2].rgb * uBeams[i * 3].w * smoothstep(uBeams[i * 3 + 1].w, uBeams[i * 3 + 2].w, -dot(l, uBeams[i * 3 + 1].xyz) / d) * max(dot(n, l) / d, 0.0) / (d2 + 0.4);
    }
    return far + all * vec3(1.0, 0.56, 0.22);` : 'return all * vec3(1.0, 0.56, 0.22);'}
  }
`;

function scene(data, design, drawn, canvas, { big }) {
  const { WebGLRenderer, Scene, PerspectiveCamera, OrthographicCamera, BufferGeometry, InstancedBufferGeometry, InstancedBufferAttribute, BufferAttribute, Mesh, LineSegments,
    MeshStandardMaterial, MeshDepthMaterial, ShaderMaterial, DataTexture, WebGLRenderTarget, DirectionalLight, PMREMGenerator, Vector2, Vector3, Vector4, Matrix4, Quaternion,
    RGBAFormat, FloatType, HalfFloatType, RGBADepthPacking, PCFSoftShadowMap, DoubleSide, BackSide, AdditiveBlending, NoBlending, LinearFilter, LinearMipmapLinearFilter,
    NoToneMapping, LinearSRGBColorSpace, SphereGeometry, PlaneGeometry } = THREE;
  const gl = new WebGLRenderer({ canvas, antialias: false, alpha: false, powerPreference: 'high-performance', preserveDrawingBuffer: big });
  gl.setPixelRatio(1); gl.autoClear = false; gl.toneMapping = NoToneMapping; gl.outputColorSpace = LinearSRGBColorSpace;
  gl.shadowMap.enabled = true; gl.shadowMap.type = PCFSoftShadowMap;

  // Looks that the story gives: other colours, and a second one that a stain has
  const worn = typeof LOOKS === 'object', given = (name) => (worn && LOOKS[name]) || {}, tint = (hex) => new THREE.Color(hex);
  for (const look of data.looks) if (given(look[0]).soft) tint(given(look[0]).soft).toArray(look, 1);

  // Places of all parts
  const rows = Math.ceil(design.parts.length * 4 / 512), state = new Float32Array(512 * rows * 4);
  const places = new DataTexture(state, 512, rows, RGBAFormat, FloatType);
  places.needsUpdate = true;

  const turns = drawn.folds.length;
  const rooms = [...(SITE.rooms ?? []).map((box) => ({ name: '', box })), ...data.plan.rooms.flatMap((room) => room.parts.map(([x0, y0, x1, y1]) => ({ name: room.name, box: [x0 / 1000 - 0.03, y0 / 1000 - 0.03, x1 / 1000 + 0.03, y1 / 1000 + 0.03] })))];
  const panes = drawn.openings.filter((o) => PANED.includes(o.kind)).map((o) => {
    const { wall, sizes: [from, to, sill, head] } = o, length = Math.hypot(wall.end[0] - wall.start[0], wall.end[1] - wall.start[1]);
    const dx = (wall.end[0] - wall.start[0]) / length, dy = (wall.end[1] - wall.start[1]) / length, middle = (from + to) / 2000;
    const flat = Math.abs(dx) > 0.5, face = (flat ? wall.start[1] : wall.start[0]) / 1000;
    const inside = [flat ? middle : face - dy * 0.5, flat ? face + dx * 0.5 : middle];
    const room = rooms.findIndex(({ box }) => inside[0] > box[0] && inside[0] < box[2] && inside[1] > box[1] && inside[1] < box[3]);
    return { at: [flat ? middle : face, flat ? face : middle, (sill + head) / 2000], out: [dy, -dx, 0], area: (to - from) * (head - sill) / 1e6, room };
  });
  if (panes.some((pane) => pane.room < 0)) throw new Error('A window without a room');
  const porch = design.parts.map((p) => ({ at: p.center, power: Number(SITE.lamp?.(p) ?? 0) })).filter(({ power }) => power > 0);
  // A shader has no empty lists: a design without rooms, windows or lamps gets one far away that gives no light
  const some = (list) => (list.length ? list : [new Vector4(0, 0, -999, 0)]);
  const defines = { ROOMS: Math.max(rooms.length, 1), PANES: Math.max(panes.length, 1), LAMPS: Math.max(porch.length, 1), FRONT: (SITE.front ?? 1e6).toFixed(3), HEIGHT: SITE.height.toFixed(3), GROUND: `vec2(${SITE.ground.center.map((v) => v.toFixed(3))})`, ...(worn && { WORN: 1 }) };

  const colors = data.looks.map(([, r, g, b, a]) => new Vector4(r, g, b, a));
  const feels = data.looks.map(([name, , , , , metal, rough]) => new Vector4(given(name).metal ?? metal, given(name).rough ?? rough, PATTERN[given(name).pattern ?? name] ?? 0, given(name).variety ?? VARIETY[name] ?? 0));
  const uniforms = {
    uState: { value: places }, uColors: { value: colors }, uFeels: { value: feels }, uWipe: { value: -99 }, uNight: { value: 0 }, uSpread: { value: 99 }, uDim: { value: 1 }, uOpen: { value: 0 },
    uAir: { value: new Vector3(1, 1, 1) }, uRooms: { value: some(rooms.map(({ box }) => new Vector4(...box))) },
    uBulbs: { value: some(rooms.map(({ box }) => new Vector4((box[0] + box[2]) / 2, (box[1] + box[3]) / 2, SITE.bulb ?? SITE.height - 0.55, 0))) },
    uPanes: { value: some(panes.map(({ at, area }) => new Vector4(...at, area))) }, uPaneN: { value: some(panes.map(({ out: n }) => new Vector4(...n, 0))) },
    uPorch: { value: some(porch.map(({ at }) => new Vector4(...at, 0))) },
    uBeams: { value: BEAMS.flatMap(({ at, way, color, cone }) => [new Vector4(...at, 0), new Vector4(...new Vector3(...way).normalize().toArray(), cone[0]), new Vector4(...color, cone[1])]) },
  };
  if (worn) Object.assign(uniforms, { uDust: { value: new Vector4(...(SITE.dust ?? [0, 0, 0, 0])) }, uHards: { value: data.looks.map(([name, r, g, b]) => new Vector4(...(given(name).hard ? tint(given(name).hard).toArray() : [r, g, b]), given(name).grey ?? 0)) } });

  const coated = feels.some((feel) => feel.z === 23);
  const patch = (material) => {
    material.defines = { ...material.defines, ...defines };
    material.onBeforeCompile = (shader) => {
      Object.assign(shader.uniforms, uniforms);
      const swap = (text, from, to) => { if (!text.includes(from)) throw new Error(`The shader has no ${from}`); return text.replace(from, to); };
      let v = `${PLACE}\nuniform vec4 uColors[${colors.length}], uFeels[${colors.length}];
        flat varying vec4 vColor; flat varying vec4 vFeel; flat varying vec4 vPart; flat varying float vGrain; varying vec3 vHome; varying vec3 vHomeN;\n${worn ? `attribute vec4 along, wide; uniform vec4 uHards[${colors.length}]; flat varying vec4 vHard; flat varying vec3 vAlong, vWide;\n` : ''}${shader.vertexShader}`;
      v = swap(v, '#include <beginnormal_vertex>', 'fetch(); vec3 objectNormal = normalize(vec3(dot(r0.xyz, normal), dot(r1.xyz, normal), dot(r2.xyz, normal)) + 1e-9);');
      v = swap(v, '#include <begin_vertex>', `vec3 transformed = placed(position);
        int look = int(kind.y + 0.5) / 4; vGrain = float(int(kind.y + 0.5) % 4); vColor = uColors[look]; vFeel = uFeels[look]; vPart = r3; vHome = position; vHomeN = normal;${worn ? 'vHard = uHards[look]; vAlong = along.xyz; vWide = wide.xyz;' : ''}`);
      shader.vertexShader = v;
      let f = `${SURFACE}\n${shader.fragmentShader}`;
      f = swap(f, '#include <color_fragment>', `
        if (vFeel.z > 24.5 || vFeel.z > 9.5 && vFeel.z < 10.5 || vFeel.z > 4.5 && vFeel.z < 5.5 && vHome.z < -0.19) { if (length(vHome.xy - GROUND) > uSpread) discard; }
        diffuseColor.rgb = paint(vColor.rgb);
        float clay = vPart.z * smoothstep(-0.02, 0.02, vHome.x + vHome.y * 0.35 + vHome.z * 0.3 - uWipe);
        float scan = vPart.z * exp(-pow((vHome.x + vHome.y * 0.35 + vHome.z * 0.3 - uWipe) * ${(5 / SIZE).toFixed(1)}, 2.0));
        diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.72, 0.74, 0.765), clay); rise *= 1.0 - clay;
        diffuseColor.a = vColor.a;`);
      f = swap(f, '#include <roughnessmap_fragment>', 'float roughnessFactor = mix(clamp(feature, 0.04, 1.0), 0.85, clay);');
      f = swap(f, '#include <metalnessmap_fragment>', 'float metalnessFactor = vFeel.x * (1.0 - clay);');
      f = swap(f, '#include <normal_fragment_maps>', 'if (rise != 0.0) normal = bent(normal, rise, vViewPosition);');
      f = swap(f, '#include <emissivemap_fragment>', `totalEmissiveRadiance = vColor.rgb * glow * (1.0 - clay) + scan * vec3(0.2, 0.75, 0.9) * 0.8;
        if (uNight > 0.0) { vec3 warm = warmth(); totalEmissiveRadiance += diffuseColor.rgb * warm * mix(1.0, 0.45, metalnessFactor); if (vColor.a < 1.0) for (int i = 0; i < PANES; i++) if (distance(vHome.xy, uPanes[i].xy) < 1.3) totalEmissiveRadiance += vec3(1.0, 0.6, 0.27) * uPaneN[i].w * (vColor.a > 0.5 ? 0.34 : 0.03); }`);
      f = swap(f, '#include <lights_fragment_end>', `#include <lights_fragment_end>
${coated ? `// Clear coat: a second, smooth surface over the paint that reflects more the flatter one looks at it
        float coat = 0.0; if (vFeel.z > 22.5 && vFeel.z < 23.5) { coat = (0.04 + 0.96 * pow(1.0 - saturate(dot(geometryNormal, geometryViewDir)), 5.0)) * (1.0 - clay); reflectedLight.indirectSpecular += coat * getIBLRadiance(geometryViewDir, geometryNormal, 0.06);
          // The tone curve of the picture takes the grey out of dark colours; paint keeps its share of it, so that it looks like its number
          vec3 all = reflectedLight.directDiffuse + reflectedLight.indirectDiffuse + reflectedLight.directSpecular + reflectedLight.indirectSpecular;
          float least = max(min(all.r, min(all.g, all.b)), 0.0);
          reflectedLight.indirectSpecular += (least < 0.04 ? 0.4 * sqrt(least) - least : 0.04) * 0.7 * (1.0 - clay) * (1.0 - 0.7 * uNight); }
        ` : ''}reflectedLight.indirectDiffuse *= uAir; reflectedLight.indirectSpecular *= uAir;`);
      shader.fragmentShader = f;
    };
    return material;
  };
  const geometry = ({ position, normal, kind, order, grain }) => {
    const g = new BufferGeometry();
    g.setAttribute('position', new BufferAttribute(position, 3)); g.setAttribute('normal', new BufferAttribute(normal, 4, true));
    g.setAttribute('kind', new BufferAttribute(kind, 2)); g.setIndex(new BufferAttribute(order, 1));
    if (grain && worn) { const both = new THREE.InterleavedBuffer(grain, 8); g.setAttribute('along', new THREE.InterleavedBufferAttribute(both, 4, 0, true)); g.setAttribute('wide', new THREE.InterleavedBufferAttribute(both, 4, 4, true)); }
    return g;
  };
  const depth = new MeshDepthMaterial({ depthPacking: RGBADepthPacking });
  depth.onBeforeCompile = (shader) => {
    shader.uniforms.uState = uniforms.uState;
    shader.vertexShader = `${PLACE}\n${shader.vertexShader}`.replace('#include <begin_vertex>', 'fetch(); vec3 transformed = placed(position);');
  };
  const world = new Scene();
  const add = (object, order = 0) => { object.frustumCulled = false; object.renderOrder = order; world.add(object); return object; };
  const solid = add(new Mesh(geometry(design.solid), patch(new MeshStandardMaterial({ roughness: 1 }))));
  solid.castShadow = solid.receiveShadow = true; solid.customDepthMaterial = depth;
  const glass = add(new Mesh(geometry(design.glass), patch(new MeshStandardMaterial({ transparent: true, depthWrite: false, side: DoubleSide }))), 3);
  glass.receiveShadow = false;

  // Open land around the design, as far as one sees; its colours come from the story
  let land = null;
  if (SITE.land) {
    const plain = new MeshStandardMaterial({ roughness: 1, transparent: true });
    plain.onBeforeCompile = (shader) => {
      Object.assign(shader.uniforms, uniforms);
      shader.vertexShader = `varying vec3 vHome;\n${shader.vertexShader}`.replace('#include <begin_vertex>', '#include <begin_vertex>\nvHome = position;');
      shader.fragmentShader = `varying vec3 vHome; uniform float uSpread, uWipe, uNight; uniform vec3 uAir; uniform vec4 uPanes[PANES], uPaneN[PANES], uPorch[LAMPS];\n${NOISE}\n${SITE.land}\n${shader.fragmentShader}`
        .replace('#include <color_fragment>', `float far = length(vHome.xy - GROUND), foot = length(fwidth(vHome.xy)); vec3 lean = vec3(0.0);
          diffuseColor.rgb = land(vHome.xy, foot, lean); float clay = smoothstep(-0.02, 0.02, vHome.x + vHome.y * 0.35 - uWipe) * step(uWipe, 90.0);
          diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.62, 0.64, 0.665), clay);
          diffuseColor.a = smoothstep(uSpread, uSpread * 0.55, far) * mix(1.0, exp(-length(vViewPosition) / 420.0), smoothstep(40.0, 160.0, uSpread));`)
        .replace('#include <normal_fragment_maps>', 'normal = normalize(normal + (viewMatrix * vec4(lean * (1.0 - clay), 0.0)).xyz);')
        .replace('#include <emissivemap_fragment>', `if (uNight > 0.0) { float all = 0.0;
          for (int i = 0; i < PANES; i++) { if (uPaneN[i].w <= 0.0) continue; vec3 l = uPanes[i].xyz - vHome; float d2 = dot(l, l), d = sqrt(d2), front = -dot(l, uPaneN[i].xyz) / d; if (front > 0.0) all += uPaneN[i].w * uPanes[i].w * front * max(l.z / d, 0.0) / (d2 + 0.5) * 0.8; }
          for (int i = 0; i < LAMPS; i++) { vec3 l = uPorch[i].xyz - vHome; float d2 = dot(l, l); all += uPorch[i].w * max(l.z / sqrt(d2), 0.06) / (d2 + 0.12) * 0.6; }
          totalEmissiveRadiance += diffuseColor.rgb * all * vec3(1.0, 0.56, 0.22); }`)
        .replace('#include <lights_fragment_end>', '#include <lights_fragment_end>\nreflectedLight.indirectDiffuse *= uAir; reflectedLight.indirectSpecular *= uAir;');
    };
    plain.defines = { ...plain.defines, ...defines };
    const wide = new PlaneGeometry(6000, 6000); wide.translate(...SITE.ground.center, -0.003);
    land = add(new Mesh(wide, plain), -1); land.receiveShadow = true; land.visible = false;
  }

  // Edges
  const inks = data.looks.map(([name]) => ({
    glass: [0.16, 0.8, 0.9], 'frosted glass': [0.16, 0.8, 0.9], 'black metal': [0.13, 0.7, 0.8], 'front door': [0.95, 0.72, 0.2], cedar: [0.8, 0.6, 0.24], shingle: [0.62, 0.27, 0.34],
    stone: [0.45, 0.6, 0.5], lumber: [0.85, 0.66, 0.36], siding: [0.5, 0.56, 0.6], concrete: [0.6, 0.64, 0.66],
  })[name] ?? given(name).ink ?? [0.86, 0.89, 0.9]);
  const edgeUniforms = { uState: uniforms.uState, uInks: { value: inks.map((c) => new Vector3(...c)) }, uDraft: { value: 0 }, uEdge: { value: 0.5 }, uPull: { value: 0.0006 }, uSpread: uniforms.uSpread };
  const edgeShape = new BufferGeometry();
  edgeShape.setAttribute('position', new BufferAttribute(design.edges.position, 3)); edgeShape.setAttribute('kind', new BufferAttribute(design.edges.kind, 2));
  const edges = add(new LineSegments(edgeShape, new ShaderMaterial({
    uniforms: edgeUniforms, transparent: true, depthWrite: false,
    vertexShader: `${PLACE} uniform vec3 uInks[${inks.length}]; uniform float uPull, uDraft; flat varying vec3 vInk; varying float vFly; varying vec3 vHome;
      void main() { fetch(); vInk = uInks[int(kind.y + 0.5) / 4]; vFly = r3.y; vHome = position; vec4 v = viewMatrix * vec4(placed(position), 1.0);
        if (uDraft < 0.5) v.xyz *= 1.0 - uPull; else v.z += 0.02; gl_Position = projectionMatrix * v; }`,
    fragmentShader: `uniform float uDraft, uEdge, uSpread; flat varying vec3 vInk; varying float vFly; varying vec3 vHome;
      void main() { if (length(vHome.xy - vec2(${SITE.ground.center.map((v) => v.toFixed(3))})) > max(uSpread, ${SITE.ground.clear.toFixed(3)})) discard; float fly = smoothstep(0.0, 0.5, vFly);
        gl_FragColor = uDraft > 0.5 ? vec4(vInk, 1.0) : vec4(mix(vec3(0.02, 0.03, 0.04), vec3(0.25, 0.8, 0.95), fly), mix(uEdge, 0.7, fly)); }`,
  })), 2);

  // The drawing
  const pen = drawn.pen, strokes = new InstancedBufferGeometry();
  strokes.setAttribute('position', new BufferAttribute(new Float32Array([0, -1, 0, 1, -1, 0, 1, 1, 0, 0, 1, 0]), 3)); strokes.setIndex([0, 1, 2, 0, 2, 3]);
  const lend = (name, size, make) => strokes.setAttribute(name, new InstancedBufferAttribute(new Float32Array(pen.flatMap(make)), size));
  lend('ends', 4, (l) => [...l.a, ...l.b]); lend('ink', 3, (l) => l.ink); lend('when', 3, (l) => [l.from, l.to, l.gone]); lend('style', 2, (l) => [l.width, l.layer]);
  strokes.instanceCount = pen.length;
  const pens = { uTime: { value: 0 }, uSize: { value: new Vector2() }, uScale: { value: 1 }, uLayers: { value: new Float32Array(8 + turns).fill(1) }, ...(turns ? { uTurn: { value: drawn.folds.map(() => new Matrix4()) } } : {}) };
  const draft = add(new Mesh(strokes, new ShaderMaterial({
    uniforms: pens, transparent: true, depthWrite: false, side: DoubleSide,
    vertexShader: `attribute vec4 ends; attribute vec3 ink, when; attribute vec2 style; uniform float uTime, uScale, uLayers[${8 + turns}]; uniform vec2 uSize;${turns ? ` uniform mat4 uTurn[${turns}];` : ''} varying vec4 vInk; varying float vSide; varying float vHalf;
      void main() {
        float k = clamp((uTime - when.x) / (when.y - when.x), 0.0, 1.0), alpha = uLayers[int(style.y + 0.5)];
        if (uTime < when.x || uTime > when.z || alpha <= 0.0) { gl_Position = vec4(0.0, 0.0, 2.0, 1.0); return; }
        float z = style.y < 3.5 ? 0.0 : ${(-0.15 * SIZE).toFixed(3)};
        vec4 a = vec4(ends.xy, z, 1.0), b = vec4(mix(ends.xy, ends.zw, k), z, 1.0);
        ${turns ? 'if (style.y > 7.5) { a.z = b.z = 0.0; mat4 turn = uTurn[int(style.y + 0.5) - 8]; a = turn * a; b = turn * b; }' : ''}
        a = projectionMatrix * viewMatrix * a; b = projectionMatrix * viewMatrix * b;
        if (a.w < 0.05 || b.w < 0.05) { gl_Position = vec4(0.0, 0.0, 2.0, 1.0); return; }
        vec2 way = (b.xy / b.w - a.xy / a.w) * uSize; float span = length(way); way = span > 1e-4 ? way / span : vec2(1.0, 0.0);
        float wide = max(style.x * uScale, 1.0); alpha *= min(style.x * uScale, 1.0); vHalf = wide * 0.5 + 0.75; vSide = position.y * vHalf;
        vec4 at = mix(a, b, position.x);
        at.xy += (vec2(-way.y, way.x) * position.y * vHalf + way * (position.x * 2.0 - 1.0) * wide * 0.4) / uSize * 2.0 * at.w;
        gl_Position = at; float fresh = exp(-max(uTime - when.y, 0.0) * 7.0); vInk = vec4(mix(ink, vec3(1.0), fresh * 0.6), alpha);
      }`,
    fragmentShader: 'varying vec4 vInk; varying float vSide, vHalf; void main() { float a = clamp(vHalf - abs(vSide), 0.0, 1.0); if (a * vInk.a <= 0.003) discard; gl_FragColor = vec4(vInk.rgb, vInk.a * a); }',
  })), 1);

  // Light
  const sun = new DirectionalLight(0xffffff, 1), sky = new DirectionalLight(0xffffff, 1);
  const middle = new Vector3(...SITE.middle);
  for (const light of [sun, sky]) {
    light.castShadow = true; light.target.position.copy(middle); light.shadow.mapSize.setScalar(big ? 4096 : 2048);
    Object.assign(light.shadow.camera, { near: 1, far: 90 }); light.shadow.normalBias = 0.022 * SIZE; light.shadow.bias = -0.0002 * SIZE;
    world.add(light, light.target);
  }
  sky.shadow.radius = big ? 1.5 : 6;
  const reach = (r) => [sun, sky].forEach(({ shadow: { camera } }) => {
    if (camera.right === r) return;
    camera.left = camera.bottom = -r; camera.right = camera.top = r; camera.updateProjectionMatrix();
  });
  // What metal, glass and stone reflect: a bright sky, a darker floor and two large lamps of a photo studio
  const studio = new Scene();
  studio.add(new Mesh(new SphereGeometry(10, 48, 32), new ShaderMaterial({
    side: BackSide, depthWrite: false, vertexShader: 'varying vec3 d; void main() { d = position; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }',
    fragmentShader: `varying vec3 d; void main() { vec3 n = normalize(d); float up = n.z; vec3 c = up > 0.0 ? mix(vec3(0.95, 0.97, 1.0), vec3(0.42, 0.56, 0.8), pow(up, 0.6)) : mix(vec3(0.5, 0.48, 0.45), vec3(0.2, 0.19, 0.18), pow(-up, 0.5));
      c += 3.0 * smoothstep(0.86, 0.93, dot(n, normalize(vec3(-0.6, -0.7, 0.55)))) + 1.4 * smoothstep(0.9, 0.95, dot(n, normalize(vec3(0.9, 0.2, 0.45)))); gl_FragColor = vec4(c, 1.0); }`,
  })));
  const pmrem = new PMREMGenerator(gl);
  world.environment = pmrem.fromScene(studio, 0.01, 0.1, 40).texture;

  // Drawings made from the solids
  const plate = (view) => {
    const fine = (big ? 150 : 110) * (view.zoom ?? 1) / SIZE, width = Math.round(view.wide * fine), height = Math.round(view.tall * fine);
    const target = new WebGLRenderTarget(width, height, { samples: 4, generateMipmaps: true, minFilter: LinearMipmapLinearFilter, magFilter: LinearFilter, anisotropy: gl.capabilities.getMaxAnisotropy() });
    const camera = new OrthographicCamera(-view.wide / 2, view.wide / 2, view.tall / 2, -view.tall / 2, 0, 60);
    const right = new Vector3(...view.right), up = new Vector3(...view.up), back = new Vector3().crossVectors(right, up);
    camera.matrixAutoUpdate = false;
    camera.matrix.makeBasis(right, up, back).setPosition(new Vector3(...view.middle).addScaledVector(back, view.cut ? 0 : 25));
    camera.matrixWorldNeedsUpdate = true;
    return { target, camera };
  };
  const mask = new ShaderMaterial({
    uniforms: { uState: uniforms.uState, uInks: edgeUniforms.uInks }, side: DoubleSide, blending: NoBlending,
    vertexShader: `${PLACE} uniform vec3 uInks[${inks.length}]; flat varying vec3 vInk; void main() { fetch(); vInk = uInks[int(kind.y + 0.5) / 4]; gl_Position = projectionMatrix * viewMatrix * vec4(placed(position), 1.0); }`,
    fragmentShader: 'flat varying vec3 vInk; void main() { gl_FragColor = gl_FrontFacing ? vec4(0.0) : vec4(vInk * 0.75, 1.0); }',
  });
  function plates(pose) {
    edgeUniforms.uDraft.value = 1; draft.visible = false; sun.castShadow = sky.castShadow = false; edges.material.blending = NoBlending;
    const kept = [solid.material, glass.material];
    solid.material = glass.material = mask;
    const env = world.environment; world.environment = null;
    for (const view of drawn.views) {
      const { target, camera } = plate(view);
      pose(state, 0, (p) => (p.stage >= view.stages[0] && p.stage <= view.stages[1]) || (view.also ?? []).includes(p.stage));
      places.needsUpdate = true;
      gl.setRenderTarget(target); gl.setClearColor(0x000000, 0); gl.clear(); gl.render(world, camera);
      const [x, y] = view.center, right = new Vector3(...view.right), up = new Vector3(...view.up);
      const flat = new Matrix4().makeBasis(new Vector3(1, 0, 0), new Vector3(0, 1, 0), new Vector3(0, 0, 1));
      const stand = new Matrix4().makeBasis(right, up, new Vector3().crossVectors(right, up));
      const sheet = new Mesh(new PlaneGeometry(view.wide * (view.zoom ?? 1), view.tall * (view.zoom ?? 1)), new ShaderMaterial({
        uniforms: { map: { value: target.texture }, uShown: { value: 0 }, uAlpha: { value: 1 } }, transparent: true, depthWrite: false, side: DoubleSide,
        vertexShader: 'varying vec2 at; void main() { at = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }',
        fragmentShader: `uniform sampler2D map; uniform float uShown, uAlpha; varying vec2 at; void main() { vec4 c = texture2D(map, at); float edge = uShown * 1.04 - at.x;
          if (edge < 0.0 || c.a < 0.02) discard; c.rgb /= max(c.a, 0.001); gl_FragColor = vec4(mix(c.rgb, vec3(1.0), 0.7 * exp(-edge * 60.0) * step(uShown, 0.999)), min(c.a * 1.25, 1.0) * uAlpha); }`,
      }));
      Object.assign(view, {
        sheet, from3: new Vector3(x, y, 0), to3: new Vector3(...view.middle), turn: new Quaternion().setFromRotationMatrix(flat), stand: new Quaternion().setFromRotationMatrix(stand),
      });
      add(sheet, 1);
      sheet.visible = false;
    }
    [solid.material, glass.material] = kept; world.environment = env;
    draft.visible = true; sun.castShadow = sky.castShadow = true; edgeUniforms.uDraft.value = 0; edges.material.blending = THREE.NormalBlending;
  }

  // The last step: glow of the lamps, the paper behind, and the tones
  const flatCamera = new OrthographicCamera(-1, 1, 1, -1, 0, 1), page = new Mesh(new PlaneGeometry(2, 2));
  const paper = new Scene(); paper.add(page); page.frustumCulled = false;
  const pass = (fragmentShader, more, extra = {}) => new ShaderMaterial({ uniforms: more, vertexShader: 'varying vec2 at; void main() { at = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }', fragmentShader, depthTest: false, depthWrite: false, blending: NoBlending, ...extra });
  const gather = pass('uniform sampler2D map; uniform float share; varying vec2 at; void main() { gl_FragColor = texture2D(map, at) * share; }', { map: { value: null }, share: { value: 1 } }, { blending: AdditiveBlending, premultipliedAlpha: true, transparent: true });
  if (SITE.air) {
    // What hangs in the air lies between the eye and the parts, by the depth of the picture
    gather.uniforms = { ...gather.uniforms, depth: { value: null }, back: { value: new Matrix4() }, eye: { value: new Vector3() }, phase: { value: 0 }, night: uniforms.uNight, seed: { value: 0 } };
    gather.fragmentShader = `uniform sampler2D map, depth; uniform mat4 back; uniform vec3 eye; uniform float share, phase, night, seed; varying vec2 at;\n${NOISE}\n${SITE.air}
      void main() { vec4 c = texture2D(map, at);
        if (phase > 0.0 && phase < 1.0) { float z = texture2D(depth, at).r; vec4 far = back * vec4(at * 2.0 - 1.0, z * 2.0 - 1.0, 1.0);
          vec4 dust = air(eye, z < 1.0 ? far.xyz / far.w : eye + normalize(far.xyz / far.w - eye) * 220.0, phase, night, fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))) + seed));
          c = vec4(c.rgb * (1.0 - dust.a) + dust.rgb * dust.a, c.a + (1.0 - c.a) * dust.a); }
        gl_FragColor = c * share; }`;
  }
  gather.blending = THREE.CustomBlending; gather.blendSrc = THREE.OneFactor; gather.blendDst = THREE.OneFactor; gather.blendSrcAlpha = THREE.OneFactor; gather.blendDstAlpha = THREE.OneFactor;
  const bright = pass(`uniform sampler2D map; uniform vec2 step; varying vec2 at; void main() { vec3 c = vec3(0.0); for (int i = 0; i < 4; i++) { vec2 o = (vec2(i % 2, i / 2) - 0.5) * 2.0 * step;
      vec3 s = min(texture2D(map, at + o).rgb, vec3(6.0)); c += s * smoothstep(0.75, 1.6, max(s.r, max(s.g, s.b))); } gl_FragColor = vec4(c * 0.25, 1.0); }`, { map: { value: null }, step: { value: new Vector2() } });
  const blur = pass('uniform sampler2D map; uniform vec2 step; varying vec2 at; void main() { vec3 c = vec3(0.0); float all = 0.0; for (int i = -8; i <= 8; i++) { float w = exp(-float(i * i) / 22.0); c += texture2D(map, at + step * float(i)).rgb * w; all += w; } gl_FragColor = vec4(c / all, 1.0); }', { map: { value: null }, step: { value: new Vector2() } });
  const finish = pass(`uniform sampler2D map, glow; uniform vec3 paper; uniform float night, bloom, ratio, horizon; varying vec2 at;
    ${SITE.sky ? `uniform mat4 skyward; uniform vec3 eye; uniform float open;\n${NOISE}\n${SITE.sky}` : ''}
    vec3 tone(vec3 c) { float s = 0.76, x = min(c.r, min(c.g, c.b)), o = x < 0.08 ? x - 6.25 * x * x : 0.04; c -= o; float p = max(c.r, max(c.g, c.b)); if (p < s) return c;
      float k = 1.0 - s, n = 1.0 - k * k / (p + k - s); c *= n / p; float g = 1.0 - 1.0 / (0.15 * (p - n) + 1.0); return mix(c, vec3(n), g); }
    float dice(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
    void main() {
      vec4 c = texture2D(map, at); c.a = clamp(c.a, 0.0, 1.0);
      vec3 lit = tone(max(c.rgb, 0.0) / max(c.a, 0.001)); lit = mix(lit * 12.92, 1.055 * pow(max(lit, 0.0), vec3(1.0 / 2.4)) - 0.055, step(0.0031308, lit));
      vec2 q = (at - vec2(0.5, 0.42)) * vec2(ratio, 1.0); float far = length(q);
      vec3 back = paper * (1.06 - 0.22 * far); back = mix(back, mix(vec3(0.34, 0.235, 0.235), vec3(0.075, 0.105, 0.18), smoothstep(0.12, 0.95, at.y)) * (1.08 - 0.35 * far), night);
      back = mix(back, vec3(0.047, 0.063, 0.082), night * smoothstep(0.012, ${(-0.03 * (SITE.haze ?? 1)).toFixed(3)}, at.y - horizon));
      ${SITE.sky ? 'vec4 way = skyward * vec4(at * 2.0 - 1.0, 1.0, 1.0); back = mix(back, sky(normalize(way.xyz / way.w - eye), night), open);' : ''}
      vec3 all = mix(back, lit, c.a) + texture2D(glow, at).rgb * bloom;
      gl_FragColor = vec4(all + (dice(at * 917.0) - 0.5) / 255.0, 1.0);
    }`, { map: { value: null }, glow: { value: null }, paper: { value: new Vector3(...PAPER) }, night: { value: 0 }, bloom: { value: 0 }, ratio: { value: 1 }, horizon: { value: 0 }, ...(SITE.sky && { skyward: { value: new Matrix4() }, eye: { value: new Vector3() }, open: { value: 0 } }) });
  const cast = (material, target) => { page.material = material; gl.setRenderTarget(target); gl.render(paper, flatCamera); };

  let one, sum, small, other, width = 0, height = 0;
  const camera = new PerspectiveCamera(26, 1, 0.5, 400);
  camera.matrixAutoUpdate = false;
  function size(w, h) {
    if (w === width && h === height) return;
    width = w; height = h; gl.setSize(w, h, false);
    for (const target of [one, sum, small, other]) target?.dispose();
    one = new WebGLRenderTarget(w, h, { type: HalfFloatType, samples: big ? 0 : 4 });
    if (SITE.air) one.depthTexture = new THREE.DepthTexture(w, h, THREE.UnsignedIntType);
    sum = big || SITE.air ? new WebGLRenderTarget(w, h, { type: FloatType, depthBuffer: false }) : null;
    [small, other] = [0, 1].map(() => new WebGLRenderTarget(Math.ceil(w / 4), Math.ceil(h / 4), { type: HalfFloatType, depthBuffer: false }));
    camera.aspect = w / h; camera.updateProjectionMatrix(); pens.uSize.value.set(w, h);
  }

  const halton = (i, base) => { let f = 1, r = 0; for (let n = i + 1; n > 0; n = Math.floor(n / base)) { f /= base; r += f * (n % base); } return r; };
  /** Draw one picture. `look(t)` sets everything that changes with the time; with many samples the light is the mean of a whole sky. */
  function draw(t, look, samples = 1, shutter = 0) {
    if (sum) { gl.setRenderTarget(sum); gl.setClearColor(0x000000, 0); gl.clear(); }
    for (let i = 0; i < samples; i++) {
      const s = look(t + shutter * i / samples);
      if (land) land.visible = uniforms.uSpread.value > 0.01;
      const a = halton(i, 2), b = halton(i, 3);
      reach(s.reach ?? SITE.reach[s.apart > 0.01 ? 1 : 0]);
      if (s.focus) { middle.fromArray(s.focus); sun.target.position.copy(middle); sky.target.position.copy(middle); }
      const height3 = samples > 1 ? 0.12 + 0.88 * a : 0.93, turn = samples > 1 ? b * Math.PI * 2 : 4.3, flat = Math.sqrt(1 - height3 * height3);
      sky.position.set(flat * Math.cos(turn), flat * Math.sin(turn), height3).multiplyScalar(45).add(middle);
      const spread = samples > 1 ? 0.035 : 0, az = mix(-2.25, -2.5, s.night) + (a - 0.5) * spread * 2, el = mix(0.80, 0.16, s.night) + (b - 0.5) * spread * 2;
      sun.position.set(Math.cos(el) * Math.cos(az), Math.cos(el) * Math.sin(az), Math.sin(el)).multiplyScalar(45).add(middle);
      sun.intensity = 2.55 * (1 - s.night) ** 1.3 + 0.34 * s.night; sun.color.setRGB(1, mix(0.955, 0.5, s.night), mix(0.89, 0.3, s.night));
      const dome = mix(0.50, 0.30, s.night);
      sky.intensity = samples > 1 ? dome * Math.PI * 2 / 1.12 : dome * Math.PI * 0.62; sky.color.setRGB(mix(0.86, 0.55, s.night), mix(0.93, 0.68, s.night), 1);
      const air = samples > 1 ? mix(0.2, 0.12, s.night) : mix(0.42, 0.2, s.night);
      uniforms.uAir.value.set(air * mix(1, 0.5, s.night), air * mix(1, 0.7, s.night), air * mix(1, 1.15, s.night));
      if (samples > 1) camera.setViewOffset(width, height, a - 0.5, halton(i, 5) - 0.5, width, height); else camera.clearViewOffset();
      places.needsUpdate = true;
      gl.setRenderTarget(one); gl.setClearColor(0x000000, 0); gl.clear(); gl.render(world, camera);
      if (SITE.air) {
        const { depth: d, back, eye, phase, seed } = gather.uniforms;
        d.value = one.depthTexture; phase.value = s.gust ?? 0; seed.value = a; eye.value.setFromMatrixPosition(camera.matrixWorld);
        back.value.multiplyMatrices(camera.matrixWorld, camera.projectionMatrixInverse);
      }
      if (samples > 1 || SITE.air) { gather.uniforms.map.value = one.texture; gather.uniforms.share.value = 1 / samples; cast(gather, sum); }
    }
    if (SITE.sky) {
      camera.clearViewOffset(); camera.updateProjectionMatrix();
      finish.uniforms.skyward.value.multiplyMatrices(camera.matrixWorld, camera.projectionMatrixInverse); finish.uniforms.eye.value.setFromMatrixPosition(camera.matrixWorld); finish.uniforms.open.value = uniforms.uOpen.value;
    }
    const picture = samples > 1 || SITE.air ? sum.texture : one.texture, night = uniforms.uNight.value;
    bright.uniforms.map.value = picture; bright.uniforms.step.value.set(1 / width, 1 / height); cast(bright, small);
    for (const wide of [1, 2.2]) {
      blur.uniforms.map.value = small.texture; blur.uniforms.step.value.set(wide * 4 / width, 0); cast(blur, other);
      blur.uniforms.map.value = other.texture; blur.uniforms.step.value.set(0, wide * 4 / height); cast(blur, small);
    }
    finish.uniforms.map.value = picture; finish.uniforms.glow.value = small.texture;
    finish.uniforms.night.value = night; finish.uniforms.bloom.value = 0.10 + 0.28 * night; finish.uniforms.ratio.value = width / height;
    finish.uniforms.horizon.value = 0.5 + 0.5 * Math.min(Math.tan(Math.asin(camera.matrixWorld.elements[10])) / Math.tan(camera.fov * Math.PI / 360), 4);
    cast(finish, null);
  }
  return { gl, state, uniforms, edgeUniforms, pens, camera, rooms, panes, porch, size, draw, plates, get size2() { return [width, height]; } };
}
