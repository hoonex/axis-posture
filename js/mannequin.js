// Exact 1:1 WebGL2 port of Axis native `src/graphics.rs` 3D upper-body mannequin + blue reference outline!
// Uses the exact `assets/upper.json` + `assets/mannequin.bin` meshes and Hermite spine/neck deformation.

const V3 = {
  add: (a, b) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]],
  sub: (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]],
  scale: (a, s) => [a[0] * s, a[1] * s, a[2] * s],
  lerp: (a, b, t) => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t],
  dot: (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2],
  cross: (a, b) => [
    a[1] * b[2] - a[2] * b[1],
    a[2] * b[0] - a[0] * b[2],
    a[0] * b[1] - a[1] * b[0],
  ],
  len: (a) => Math.hypot(a[0], a[1], a[2]),
  norm: (a, fb = [0, 1, 0]) => {
    const l = Math.hypot(a[0], a[1], a[2]);
    return l > 1e-6 ? [a[0] / l, a[1] / l, a[2] / l] : fb;
  },
  clampLen: (a, max) => {
    const l = Math.hypot(a[0], a[1], a[2]);
    return l > max ? [a[0] * (max / l), a[1] * (max / l), a[2] * (max / l)] : a;
  },
};

const Q = {
  id: () => [0, 0, 0, 1],
  mul: (a, b) => [
    a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
    a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
    a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
    a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
  ],
  inv: (q) => [-q[0], -q[1], -q[2], q[3]],
  rotX: (rad) => [Math.sin(rad * 0.5), 0, 0, Math.cos(rad * 0.5)],
  rotY: (rad) => [0, Math.sin(rad * 0.5), 0, Math.cos(rad * 0.5)],
  rotAxis: (axis, rad) => {
    const s = Math.sin(rad * 0.5);
    return [axis[0] * s, axis[1] * s, axis[2] * s, Math.cos(rad * 0.5)];
  },
  fromArc: (from, to) => {
    const a = V3.norm(from, [0, 1, 0]);
    const b = V3.norm(to, [0, 1, 0]);
    const d = V3.dot(a, b);
    if (d > 0.999999) return [0, 0, 0, 1];
    if (d < -0.999999) {
      let ax = V3.cross([1, 0, 0], a);
      if (V3.len(ax) < 1e-4) ax = V3.cross([0, 0, 1], a);
      ax = V3.norm(ax);
      return [ax[0], ax[1], ax[2], 0];
    }
    const c = V3.cross(a, b);
    const w = 1 + d;
    const l = Math.hypot(c[0], c[1], c[2], w);
    return [c[0] / l, c[1] / l, c[2] / l, w / l];
  },
  vec: (q, v) => {
    const u = [q[0], q[1], q[2]];
    const t = V3.scale(V3.cross(u, v), 2);
    return V3.add(V3.add(v, V3.scale(t, q[3])), V3.cross(u, t));
  },
};

function smooth(x, a, b) {
  const t = Math.max(0, Math.min(1, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
}

function bend(root, tip, u, len) {
  const t = Math.max(0, Math.min(1, u));
  const s = 1 - t;
  const offset = V3.scale(V3.sub(V3.scale(root, t * s * s), V3.scale(tip, t * t * s)), len);
  const slope = V3.add(V3.scale(root, s * (1 - 3 * t)), V3.scale(tip, t * (3 * t - 2)));
  return [offset, Q.fromArc([0, 1, 0], V3.norm([slope[0], 1 + slope[1], slope[2]]))];
}

function headRotation(eyes, pitchDeg) {
  const ex = V3.norm(eyes || [1, 0, 0], [1, 0, 0]);
  const base = Q.fromArc([1, 0, 0], ex);
  const pitch = Q.rotAxis(ex, -(pitchDeg || 0) * Math.PI / 180);
  return Q.mul(pitch, base);
}

function leverGain(vec) {
  if (!vec) return 0;
  const h = Math.hypot(vec[0], vec[2]);
  const a = Math.atan2(h, Math.max(vec[1], 1e-4));
  return Math.min(1, Math.sin(a) * 2.2);
}

export function poseFromSample(sample, nodOverride = null) {
  let neck = sample?.neck || null;
  let trunk = sample?.trunk || null;
  let shoulders = sample?.shoulders || [1, 0, 0];
  let eyes = sample?.eyes || [1, 0, 0];

  // Support native Axis `pose-cases-v1.json` format (`frame.points`: ear_l/r, shoulder_l/r, hip_l/r)
  const pts = sample?.frame?.points;
  if (pts) {
    const pt = (k) => {
      const v = pts[k];
      return Array.isArray(v) && v.length >= 3 && v.every((n) => typeof n === 'number' && Number.isFinite(n))
        ? [-v[0], v[1], v[2]]
        : null;
    };
    const el = pt('ear_l'), er = pt('ear_r');
    const sl = pt('shoulder_l'), sr = pt('shoulder_r');
    const hl = pt('hip_l'), hr = pt('hip_r');
    const mid = (a, b) => (a && b ? [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5] : null);
    const across = (a, b) => {
      if (!a || !b) return null;
      const d = V3.sub(a, b);
      return V3.len(d) > 1e-5 ? V3.norm(d) : null;
    };
    const eMid = mid(el, er);
    const sMid = mid(sl, sr);
    const hMid = mid(hl, hr);
    const rawNeck = eMid && sMid ? V3.sub(eMid, sMid) : null;
    const rawTrunk = sMid && hMid ? V3.sub(sMid, hMid) : null;
    neck = rawNeck && V3.len(rawNeck) > 1e-5 ? rawNeck : null;
    trunk = rawTrunk && V3.len(rawTrunk) > 1e-5 ? rawTrunk : null;
    shoulders = across(sl, sr) || [1, 0, 0];
    eyes = across(el, er) || [1, 0, 0];
  }

  const pitch = nodOverride !== null ? nodOverride : (sample?.pitch ?? sample?.frame?.imu?.pitch ?? 0);
  const neckDeg = neck ? (Math.atan2(Math.hypot(neck[0], neck[2]), Math.max(neck[1], 1e-4)) * 180) / Math.PI : null;
  const trunkDeg = trunk ? (Math.atan2(Math.hypot(trunk[0], trunk[2]), Math.max(trunk[1], 1e-4)) * 180) / Math.PI : null;
  const tiltDeg = (Math.atan2(shoulders[1], Math.hypot(shoulders[0], shoulders[2])) * 180) / Math.PI;
  return {
    id: sample?.id || null,
    name: sample?.name || null,
    neck,
    trunk,
    shoulders,
    eyes,
    pitch,
    neckDeg,
    trunkDeg,
    tiltDeg,
    load: neck ? { lower: neck, upper: neck } : null,
  };
}

export function uprightPose() {
  return {
    neck: [0, 0.20, 0],
    trunk: [0, 0.50, 0],
    shoulders: [1, 0, 0],
    eyes: [1, 0, 0],
    pitch: 0,
    neckDeg: 0,
    trunkDeg: 0,
    tiltDeg: 0,
    load: { lower: [0, 0.20, 0], upper: [0, 0.20, 0] },
  };
}

export function blendPose(a, b, t) {
  const lerpOpt = (u, v) => (u && v ? V3.lerp(u, v, t) : (t < 0.5 ? u : v));
  const neck = lerpOpt(a.neck, b.neck);
  const trunk = lerpOpt(a.trunk, b.trunk);
  const shoulders = V3.norm(V3.lerp(a.shoulders, b.shoulders, t), [1, 0, 0]);
  const eyes = V3.norm(V3.lerp(a.eyes, b.eyes, t), [1, 0, 0]);
  const pitch = (a.pitch ?? 0) + ((b.pitch ?? 0) - (a.pitch ?? 0)) * t;
  return poseFromSample({ neck, trunk, shoulders, eyes, pitch }, pitch);
}

let sharedMeshPromise = null;

export function loadAxisMesh() {
  if (!sharedMeshPromise) {
    sharedMeshPromise = Promise.all([
      fetch('assets/upper.json').then((r) => r.json()),
      fetch('assets/mannequin.bin').then((r) => r.arrayBuffer()),
    ]).then(([upper, binBuf]) => {
      const decodeB64 = (str) => {
        const raw = atob(str);
        const bytes = new Uint8Array(raw.length);
        for (let i = 0; i < raw.length; i++) bytes[i] = raw.charCodeAt(i);
        return bytes;
      };
      const posBytes = decodeB64(upper.positions);
      const idxBytes = decodeB64(upper.indices);
      const posView = new DataView(posBytes.buffer);
      const idxView = new DataView(idxBytes.buffer);
      const bodyVerts = posBytes.length / 6;
      const points = new Float32Array((bodyVerts) * 3);
      for (let i = 0; i < bodyVerts; i++) {
        points[i * 3] = posView.getInt16(i * 6, true) / 50000;
        points[i * 3 + 1] = posView.getInt16(i * 6 + 2, true) / 50000;
        points[i * 3 + 2] = posView.getInt16(i * 6 + 4, true) / 50000;
      }
      const bodyIdxCount = idxBytes.length / 2;
      const binView = new DataView(binBuf);
      const headVerts = binView.getUint32(0, true);
      const headOffset = 4;
      const triOffset = headOffset + headVerts * 24;
      const headTriCount = (binBuf.byteLength - triOffset) / 2;

      const allPoints = new Float32Array((bodyVerts + headVerts) * 3);
      allPoints.set(points, 0);
      const headNormals = new Float32Array(headVerts * 3);
      for (let i = 0; i < headVerts; i++) {
        const o = headOffset + i * 24;
        allPoints[(bodyVerts + i) * 3] = binView.getFloat32(o, true);
        allPoints[(bodyVerts + i) * 3 + 1] = binView.getFloat32(o + 4, true);
        allPoints[(bodyVerts + i) * 3 + 2] = binView.getFloat32(o + 8, true);
        headNormals[i * 3] = binView.getFloat32(o + 12, true);
        headNormals[i * 3 + 1] = binView.getFloat32(o + 16, true);
        headNormals[i * 3 + 2] = binView.getFloat32(o + 20, true);
      }

      const indices = new Uint32Array(bodyIdxCount + headTriCount);
      for (let i = 0; i < bodyIdxCount; i++) indices[i] = idxView.getUint16(i * 2, true);
      for (let i = 0; i < headTriCount; i++) indices[bodyIdxCount + i] = bodyVerts + binView.getUint16(triOffset + i * 2, true);

      return {
        points: allPoints,
        indices,
        neckEnd: bodyVerts,
        headVerts,
        headNormals,
        bodyIdxCount,
      };
    });
  }
  return sharedMeshPromise;
}

const MANNEQUIN_VS = `#version 300 es
layout(location=0) in vec3 a_pos;
layout(location=1) in vec3 a_norm;
layout(location=2) in vec2 a_tint;
out vec3 v_n;
out vec2 v_k;
void main() {
  v_n = a_norm;
  v_k = a_tint;
  gl_Position = vec4(a_pos, 1.0);
}`;

const MANNEQUIN_FS = `#version 300 es
precision highp float;
in vec3 v_n;
in vec2 v_k;
uniform float u_dark;
uniform float u_mask;
out vec4 fragColor;
void main() {
  if (v_k.y < 0.01) discard;
  if (u_mask > 0.5) {
    fragColor = vec4(1.0, 1.0, 1.0, 1.0);
    return;
  }
  vec3 N = normalize(v_n);
  float key = dot(N, normalize(vec3(-0.58, 0.85, 0.64)));
  float rim = pow(1.0 - abs(N.z), 2.0);
  vec3 lightShade = mix(vec3(0.48, 0.55, 0.63), vec3(0.99, 0.995, 1.0), smoothstep(-0.86, 0.98, key))
                  + vec3(0.06, 0.11, 0.12) * rim + 0.04 * N.y;
  vec3 darkShade  = mix(vec3(0.24, 0.30, 0.40), vec3(0.88, 0.92, 0.98), smoothstep(-0.82, 0.96, key))
                  + vec3(0.12, 0.30, 0.38) * rim + 0.05 * N.y;
  vec3 shade = mix(lightShade, darkShade, u_dark);
  vec3 warm = vec3(1.0, 0.27, 0.18) * (0.9 + 0.14 * key);
  vec3 col = mix(shade, warm, clamp(v_k.x, 0.0, 1.0));
  fragColor = vec4(col * v_k.y, v_k.y);
}`;

const OUTLINE_VS = `#version 300 es
const vec2 POS[3] = vec2[](vec2(-1.0,-1.0), vec2(3.0,-1.0), vec2(-1.0,3.0));
out vec2 v_uv;
void main() {
  v_uv = POS[gl_VertexID] * 0.5 + 0.5;
  gl_Position = vec4(POS[gl_VertexID], 0.0, 1.0);
}`;

const OUTLINE_FS = `#version 300 es
precision highp float;
in vec2 v_uv;
uniform sampler2D u_maskTex;
uniform vec2 u_texel;
uniform vec4 u_color;
out vec4 fragColor;
void main() {
  float c = texture(u_maskTex, v_uv).r;
  if (c > 0.5) discard;
  float hit = 0.0;
  for (int x = -2; x <= 2; x++) {
    for (int y = -2; y <= 2; y++) {
      if (x*x + y*y <= 5) {
        hit = max(hit, texture(u_maskTex, v_uv + vec2(float(x), float(y)) * u_texel).r);
      }
    }
  }
  if (hit < 0.5) discard;
  fragColor = vec4(u_color.rgb * u_color.a, u_color.a);
}`;

const RING_VS = `#version 300 es
layout(location=0) in vec2 a_pos;
void main() { gl_Position = vec4(a_pos, 0.95, 1.0); }`;
const RING_FS = `#version 300 es
precision highp float;
uniform vec4 u_color;
out vec4 fragColor;
void main() { fragColor = vec4(u_color.rgb * u_color.a, u_color.a); }`;

export class AxisStage3D {
  constructor(canvas, mesh, opts = {}) {
    this.canvas = canvas;
    this.mesh = mesh;
    this.interactive = opts.interactive !== false;
    this.yaw = opts.yaw ?? 42;
    this.tilt = opts.tilt ?? 6;
    this.targetYaw = this.yaw;
    this.targetTilt = this.tilt;
    this.zoom = opts.zoom ?? 1;
    this.mirror = false;
    this.dark = false;
    this.showOutline = opts.showOutline !== false;

    const gl = canvas.getContext('webgl2', { antialias: true, alpha: true, premultipliedAlpha: true });
    this.gl = gl;
    if (!gl) return;

    this.prog = this._makeProgram(MANNEQUIN_VS, MANNEQUIN_FS);
    this.outProg = this._makeProgram(OUTLINE_VS, OUTLINE_FS);
    this.ringProg = this._makeProgram(RING_VS, RING_FS);

    this.vao = gl.createVertexArray();
    gl.bindVertexArray(this.vao);
    this.vbo = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, this.vbo);
    gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 32, 0);
    gl.enableVertexAttribArray(1); gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 32, 12);
    gl.enableVertexAttribArray(2); gl.vertexAttribPointer(2, 2, gl.FLOAT, false, 32, 24);
    this.ebo = gl.createBuffer();
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.ebo);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, mesh.indices, gl.STATIC_DRAW);
    gl.bindVertexArray(null);

    this.ringVao = gl.createVertexArray();
    this.ringVbo = gl.createBuffer();
    gl.bindVertexArray(this.ringVao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.ringVbo);
    gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 8, 0);
    gl.bindVertexArray(null);

    this.emptyVao = gl.createVertexArray();
    this.fbo = gl.createFramebuffer();
    this.maskTex = gl.createTexture();
    this.fboW = 0; this.fboH = 0;
    this.vbuf = new Float32Array((mesh.neckEnd + mesh.headVerts) * 8);
    this.posCache = new Float32Array(mesh.neckEnd * 3);
    this.normCache = new Float32Array(mesh.neckEnd * 3);

    if (this.interactive) this._bindOrbit();
  }

  _makeProgram(vsSrc, fsSrc) {
    const gl = this.gl;
    const compile = (type, src) => {
      const s = gl.createShader(type);
      gl.shaderSource(s, src);
      gl.compileShader(s);
      return s;
    };
    const p = gl.createProgram();
    gl.attachShader(p, compile(gl.VERTEX_SHADER, vsSrc));
    gl.attachShader(p, compile(gl.FRAGMENT_SHADER, fsSrc));
    gl.linkProgram(p);
    return p;
  }

  _bindOrbit() {
    let dragging = false, lx = 0, ly = 0;
    this.canvas.addEventListener('pointerdown', (e) => {
      dragging = true; lx = e.clientX; ly = e.clientY;
      this.canvas.setPointerCapture(e.pointerId);
    });
    this.canvas.addEventListener('pointermove', (e) => {
      if (!dragging) return;
      const dx = e.clientX - lx; const dy = e.clientY - ly;
      lx = e.clientX; ly = e.clientY;
      this.targetYaw = (this.targetYaw + dx * 0.48 * (this.mirror ? -1 : 1));
      this.targetTilt = Math.max(-28, Math.min(34, this.targetTilt + dy * 0.35));
      this.yaw = this.targetYaw; this.tilt = this.targetTilt;
    });
    const end = () => { dragging = false; };
    this.canvas.addEventListener('pointerup', end);
    this.canvas.addEventListener('pointercancel', end);
    this.canvas.addEventListener('wheel', (e) => {
      e.preventDefault();
      this.zoom = Math.max(0.72, Math.min(1.85, this.zoom * (e.deltaY > 0 ? 0.93 : 1.07)));
    }, { passive: false });
    this.canvas.addEventListener('dblclick', () => {
      this.setPreset(42, 6); this.zoom = 1;
    });
  }

  setPreset(yaw, tilt) {
    this.targetYaw = yaw;
    this.targetTilt = tilt;
  }

  _ensureSize() {
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const w = Math.max(2, Math.round(this.canvas.clientWidth * dpr));
    const h = Math.max(2, Math.round(this.canvas.clientHeight * dpr));
    if (this.canvas.width !== w || this.canvas.height !== h) {
      this.canvas.width = w; this.canvas.height = h;
    }
    if (this.fboW !== w || this.fboH !== h) {
      const gl = this.gl;
      this.fboW = w; this.fboH = h;
      gl.bindTexture(gl.TEXTURE_2D, this.maskTex);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      gl.bindFramebuffer(gl.FRAMEBUFFER, this.fbo);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, this.maskTex, 0);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    }
    return [w, h];
  }

  _buildCamera(w, h, refPose) {
    const rot = Q.mul(Q.rotX(this.tilt * Math.PI / 180), Q.rotY(this.yaw * Math.PI / 180));
    const origin = refPose.trunk || [0, 0, 0];
    const offset = (refPose.trunk ? 0.32 : 0.08) * this.zoom;
    const head = Q.vec(rot, V3.add(origin, refPose.neck || [0, 0, 0]));
    let scale = Math.min(h * 0.82, w / 0.86);
    scale = Math.min(scale, (w * 0.45) / (Math.abs(head[0]) + 0.13), (h * (0.39 + offset / this.zoom)) / (Math.max(head[1], 0) + 0.135));
    scale *= this.zoom;
    const horiz = this.mirror ? -1 : 1;
    return {
      w, h, rot, origin, offset, scale, horiz,
      view: (v) => Q.vec(rot, V3.add(v, origin)),
      clip: (q) => [(q[0] * horiz * scale) * 2 / w, (q[1] * scale) * 2 / h - 2 * offset, -q[2]],
    };
  }

  _deform(pose, cam) {
    const m = this.mesh;
    const trunk = pose.trunk || [0, 0.5, 0];
    const trunkLen = V3.len(trunk);
    const axis = V3.norm(trunk, [0, 1, 0]);
    const torso = Q.fromArc([0, 1, 0], axis);
    const torsoInv = Q.inv(torso);
    const up = Q.vec(torsoInv, [0, 1, 0]);
    const denom = Math.max(up[1], 0.4);
    const spineSlope = V3.clampLen([up[0] / denom, 0, up[2] / denom], 0.85);
    const shrug = Q.fromArc([1, 0, 0], V3.norm(Q.vec(torsoInv, pose.shoulders || [1, 0, 0]), [1, 0, 0]));

    const neck = pose.neck || [0, 0.05, 0];
    const neckLen = V3.len(neck);
    const neckRot = Q.fromArc([0, 1, 0], V3.norm(neck, [0, 1, 0]));
    const neckInv = Q.inv(neckRot);
    const head = headRotation(pose.eyes, pose.pitch || 0);
    const tangent = (v, w) => {
      const iv = Q.vec(neckInv, v);
      return V3.clampLen([iv[0] * w, 0, iv[2] * w], 0.6);
    };
    const root = pose.trunk ? tangent(axis, 0.48) : [0, 0, 0];
    const tip = tangent(Q.vec(head, [0, 1, 0]), 0.72);
    const back = Q.vec(torsoInv, V3.norm([-axis[0], 0, -axis[2]], [0, 0, 0]));
    const load = pose.load || { lower: [0, 0.2, 0], upper: [0, 0.2, 0] };
    const lowerDir = Q.vec(neckInv, V3.norm(V3.scale(load.lower, -1), [0, 0, 0]));
    const upperDir = Q.vec(neckInv, V3.norm(V3.scale(load.upper, -1), [0, 0, 0]));
    const lowGain = leverGain(load.lower);
    const highGain = leverGain(load.upper);

    const out = this.vbuf;
    const posCache = this.posCache;
    const normCache = this.normCache;
    normCache.fill(0);

    for (let i = 0; i < m.neckEnd; i++) {
      const vx = m.points[i * 3], vy = m.points[i * 3 + 1], vz = m.points[i * 3 + 2];
      const ax = Math.abs(vx);
      let heat = 0;
      let alpha = 1;
      if (vy > 0.005 && ax < 0.112 && pose.load) {
        const rad = V3.norm([vx, 0, vz + 0.009], [0, 0, 0]);
        const b1 = lowGain * Math.pow(Math.max(0, V3.dot(rad, lowerDir)), 1.35) * Math.exp(-Math.pow((vy - 0.063) / 0.047, 2));
        const b2 = highGain * Math.pow(Math.max(0, V3.dot(rad, upperDir)), 1.35) * Math.exp(-Math.pow((vy - 0.122) / 0.040, 2));
        heat = (b1 + b2) * (1 - smooth(ax, 0.045, 0.112)) * smooth(vy, 0.005, 0.038);
      } else if (vy <= 0.005 && pose.trunk) {
        const rad = V3.norm([vx, 0, vz], [0, 0, 0]);
        heat = 2.1 * Math.hypot(axis[0], axis[2]) * Math.exp(-Math.pow((vy + 0.32) / 0.13, 2)) * Math.pow(Math.max(0, V3.dot(rad, back)), 1.4);
      }
      if (!pose.trunk) alpha = smooth(vy, -0.145, -0.018);

      const sv = V3.lerp([vx, vy, vz], Q.vec(shrug, [vx, vy, vz]), smooth(vy, -0.30, -0.025));
      const [sOff, sQ] = bend(spineSlope, [0, 0, 0], 1 + sv[1] * 2, trunkLen);
      let body = Q.vec(torso, V3.add(V3.add(sOff, [0, sv[1] * 2 * trunkLen, 0]), Q.vec(sQ, [sv[0], 0, sv[2]])));
      const weight = smooth(vy, -0.012, 0.107) * (1 - smooth(ax, 0.058, 0.145));
      if (weight > 0) {
        const [nOff, nQ] = bend(root, tip, vy / 0.2, neckLen);
        const pos = V3.add(V3.add(Q.vec(nQ, [vx, 0, vz + 0.009]), nOff), [0, vy * neckLen / 0.2, -0.009]);
        body = V3.lerp(body, Q.vec(neckRot, pos), weight);
      }
      const q = cam.view(body);
      posCache[i * 3] = q[0]; posCache[i * 3 + 1] = q[1]; posCache[i * 3 + 2] = q[2];
      const [cx, cy, cz] = cam.clip(q);
      const o = i * 8;
      out[o] = cx; out[o + 1] = cy; out[o + 2] = cz;
      out[o + 6] = Math.min(1, heat); out[o + 7] = alpha;
    }

    for (let t = 0; t < m.bodyIdxCount; t += 3) {
      const a = m.indices[t] * 3, b = m.indices[t + 1] * 3, c = m.indices[t + 2] * 3;
      const abx = posCache[b] - posCache[a], aby = posCache[b + 1] - posCache[a + 1], abz = posCache[b + 2] - posCache[a + 2];
      const acx = posCache[c] - posCache[a], acy = posCache[c + 1] - posCache[a + 1], acz = posCache[c + 2] - posCache[a + 2];
      const nx = aby * acz - abz * acy, ny = abz * acx - abx * acz, nz = abx * acy - aby * acx;
      normCache[a] += nx; normCache[a + 1] += ny; normCache[a + 2] += nz;
      normCache[b] += nx; normCache[b + 1] += ny; normCache[b + 2] += nz;
      normCache[c] += nx; normCache[c + 1] += ny; normCache[c + 2] += nz;
    }
    for (let i = 0; i < m.neckEnd; i++) {
      const l = Math.hypot(normCache[i * 3], normCache[i * 3 + 1], normCache[i * 3 + 2]) || 1;
      out[i * 8 + 3] = normCache[i * 3] / l;
      out[i * 8 + 4] = normCache[i * 3 + 1] / l;
      out[i * 8 + 5] = normCache[i * 3 + 2] / l;
    }

    const headRot = Q.mul(cam.rot, head);
    const center = cam.view(neck);
    for (let i = 0; i < m.headVerts; i++) {
      const pi = (m.neckEnd + i) * 3;
      const v = Q.vec(headRot, [m.points[pi], m.points[pi + 1], m.points[pi + 2]]);
      const n = Q.vec(headRot, [m.headNormals[i * 3], m.headNormals[i * 3 + 1], m.headNormals[i * 3 + 2]]);
      const [cx, cy, cz] = cam.clip(V3.add(center, v));
      const o = (m.neckEnd + i) * 8;
      out[o] = cx; out[o + 1] = cy; out[o + 2] = cz;
      out[o + 3] = n[0]; out[o + 4] = n[1]; out[o + 5] = n[2];
      out[o + 6] = 0; out[o + 7] = pose.neck ? 1 : 0;
    }
    return out;
  }

  render(pose, refPose = uprightPose()) {
    const gl = this.gl;
    if (!gl) return;
    // Smooth shortest-angle preset easing
    let dy = ((this.targetYaw - this.yaw + 540) % 360) - 180;
    this.yaw += dy * 0.16;
    this.tilt += (this.targetTilt - this.tilt) * 0.16;

    const [w, h] = this._ensureSize();
    const cam = this._buildCamera(w, h, refPose);

    gl.viewport(0, 0, w, h);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);

    // 1. Subtle studio floor rings when tilted
    if (pose.trunk && Math.abs(this.tilt) > 1.5) {
      gl.disable(gl.DEPTH_TEST);
      gl.useProgram(this.ringProg);
      gl.uniform4fv(
        gl.getUniformLocation(this.ringProg, 'u_color'),
        this.dark ? [0.58, 0.64, 0.72, 0.20] : [0.05, 0.08, 0.10, 0.12]
      );
      gl.bindVertexArray(this.ringVao);
      const base = [-pose.trunk[0], -pose.trunk[1] - 0.035, -pose.trunk[2]];
      for (const rad of [0.24, 0.34, 0.44]) {
        const pts = new Float32Array(128);
        for (let i = 0; i < 64; i++) {
          const a = (i / 64) * Math.PI * 2;
          const c = cam.clip(cam.view([base[0] + rad * Math.sin(a), base[1], base[2] + rad * Math.cos(a)]));
          pts[i * 2] = c[0]; pts[i * 2 + 1] = c[1];
        }
        gl.bindBuffer(gl.ARRAY_BUFFER, this.ringVbo);
        gl.bufferData(gl.ARRAY_BUFFER, pts, gl.STREAM_DRAW);
        gl.drawArrays(gl.LINE_LOOP, 0, 64);
      }
    }

    // 2. Render live 3D mannequin with native Axis studio lighting & warm deviation heat
    gl.enable(gl.DEPTH_TEST);
    const liveVerts = this._deform(pose, cam);
    gl.useProgram(this.prog);
    gl.uniform1f(gl.getUniformLocation(this.prog, 'u_dark'), this.dark ? 1.0 : 0.0);
    gl.uniform1f(gl.getUniformLocation(this.prog, 'u_mask'), 0.0);
    gl.bindVertexArray(this.vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.vbo);
    gl.bufferData(gl.ARRAY_BUFFER, liveVerts, gl.STREAM_DRAW);
    gl.drawElements(gl.TRIANGLES, this.mesh.indices.length, gl.UNSIGNED_INT, 0);

    // 3. Render crisp blue reference silhouette outline via offscreen mask + edge pass
    if (this.showOutline) {
      const refVerts = this._deform(refPose, cam);
      gl.bindFramebuffer(gl.FRAMEBUFFER, this.fbo);
      gl.viewport(0, 0, w, h);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.disable(gl.DEPTH_TEST);
      gl.uniform1f(gl.getUniformLocation(this.prog, 'u_mask'), 1.0);
      gl.bufferData(gl.ARRAY_BUFFER, refVerts, gl.STREAM_DRAW);
      gl.drawElements(gl.TRIANGLES, this.mesh.indices.length, gl.UNSIGNED_INT, 0);

      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.viewport(0, 0, w, h);
      gl.useProgram(this.outProg);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, this.maskTex);
      gl.uniform1i(gl.getUniformLocation(this.outProg, 'u_maskTex'), 0);
      gl.uniform2f(gl.getUniformLocation(this.outProg, 'u_texel'), 1 / w, 1 / h);
      gl.uniform4fv(
        gl.getUniformLocation(this.outProg, 'u_color'),
        this.dark ? [0.38, 0.70, 1.0, 0.92] : [0.15, 0.42, 0.92, 0.88]
      );
      gl.bindVertexArray(this.emptyVao);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    }
  }
}
