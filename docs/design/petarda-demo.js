// Пробная площадка «Петарды 3D»: настоящий лепной енот (assets/art/clay) и рисунки двора, одна бомба.
// Временный код: в игру едет не он, а petarda-bomb.js. Правила здесь — черновик для Rust.
(async () => {
const cv = document.getElementById('play'), mm = document.getElementById('mini');
const gl = cv.getContext('webgl2', { antialias: true });
if (!gl) { cv.replaceWith('Нет WebGL2'); return; }
const B = window.BOMB, N = B.nums, A = window.PETARDA_ASSETS;
const mute = location.search.includes('mute');

// ---------------------------------------------------------------- числа и матрицы
const add = (a, b) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]], sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const mul = (a, k) => [a[0] * k, a[1] * k, a[2] * k], dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const len = (a) => Math.hypot(...a), norm = (a) => mul(a, 1 / (len(a) || 1));
const lerp = (a, b, k) => a + (b - a) * k, lerp3 = (a, b, k) => [lerp(a[0], b[0], k), lerp(a[1], b[1], k), lerp(a[2], b[2], k)];
const clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x));
/// столбцы: оси x, y, z и начало
const frame = (x, y, z, o) => new Float32Array([...x, 0, ...y, 0, ...z, 0, ...o, 1]);
const mm4 = (a, b) => { const r = new Float32Array(16); for (let c = 0; c < 4; c++) for (let i = 0; i < 4; i++) r[c * 4 + i] = a[i] * b[c * 4] + a[4 + i] * b[c * 4 + 1] + a[8 + i] * b[c * 4 + 2] + a[12 + i] * b[c * 4 + 3]; return r; };
const at = (M, p) => [0, 1, 2].map((i) => M[i] * p[0] + M[4 + i] * p[1] + M[8 + i] * p[2] + M[12 + i]);
const view = (eye, fwd) => { const z = mul(fwd, -1), x = norm(cross([0, 0, 1], z)), y = cross(z, x); return new Float32Array([x[0], y[0], z[0], 0, x[1], y[1], z[1], 0, x[2], y[2], z[2], 0, -dot(x, eye), -dot(y, eye), -dot(z, eye), 1]); };
const persp = (fovy, asp, n, f) => { const t = 1 / Math.tan(fovy / 2); return new Float32Array([t / asp, 0, 0, 0, 0, t, 0, 0, 0, 0, (f + n) / (n - f), -1, 0, 0, 2 * f * n / (n - f), 0]); };

// ---------------------------------------------------------------- шейдеры
const prog = (v, f) => {
  const p = gl.createProgram();
  for (const [t, s] of [[gl.VERTEX_SHADER, v], [gl.FRAGMENT_SHADER, f]]) {
    const sh = gl.createShader(t); gl.shaderSource(sh, '#version 300 es\nprecision highp float;precision highp int;\n' + s); gl.compileShader(sh);
    if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(sh));
    gl.attachShader(p, sh);
  }
  gl.linkProgram(p);
  if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p));
  const u = {}; for (let i = 0; i < gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS); i++) { const n = gl.getActiveUniform(p, i).name; u[n.replace('[0]', '')] = gl.getUniformLocation(p, n); }
  return { p, u };
};
/// тёплые пятна фонарей и ночь — как в space.wesl, только проще
const NIGHT = `
uniform vec3 uEye;
vec3 night(vec3 c,vec3 w){
 float a=0.;vec2 L[5]=vec2[](vec2(-140,70),vec2(140,-70),vec2(0,0),vec2(-120,-90),vec2(130,95));
 for(int i=0;i<5;i++)a=max(a,1.-length(w.xy-L[i])/95.);
 float k=smoothstep(.04,.14,a)*.4+smoothstep(.32,.38,a)*.3+smoothstep(.6,.66,a)*.3;
 vec3 g=vec3(dot(c,vec3(.3,.59,.11)));
 vec3 o=mix(mix(g,c,.88)*vec3(.62,.76,.9),c*vec3(1.3,1.04,.74),k);
 return mix(o,vec3(.055,.11,.14),smoothstep(230.,520.,length(w-uEye)));}`;
// лепной чушпан: двойные кватернионы, тушь — вывернутой оболочкой
const clay = prog(`
layout(location=0)in vec4 place;layout(location=1)in vec4 normal;layout(location=2)in vec4 color;layout(location=3)in vec4 extra;
layout(location=4)in uvec4 bone;layout(location=5)in vec4 weight;
uniform vec4 uB[128],uSq;uniform mat4 uVP,uM;uniform float uInk;uniform vec3 uEye;
out vec3 vW,vN;out vec4 vC,vX;
vec3 turned(vec4 q,vec3 v){vec3 t=2.*cross(q.xyz,v);return v+q.w*t+cross(q.xyz,t);}
void main(){
 ivec4 b=ivec4(bone)*2;vec4 q0=uB[b.x];
 float w1=weight.y*(dot(uB[b.y],q0)<0.?-1.:1.),w2=weight.z*(dot(uB[b.z],q0)<0.?-1.:1.),w3=weight.w*(dot(uB[b.w],q0)<0.?-1.:1.);
 vec4 q=q0*weight.x+uB[b.y]*w1+uB[b.z]*w2+uB[b.w]*w3,u=uB[b.x+1]*weight.x+uB[b.y+1]*w1+uB[b.z+1]*w2+uB[b.w+1]*w3;
 float l=length(q);q/=l;u/=l;
 vec3 p=turned(q,place.xyz)+2.*(q.w*u.xyz-u.w*q.xyz+cross(q.xyz,u.xyz));
 vec3 foot=vec3(0,0,uSq.w);p=(p-foot)*uSq.xyz+foot;
 vN=normalize((uM*vec4(turned(q,normal.xyz)/uSq.xyz,0)).xyz);vW=(uM*vec4(p,1)).xyz;
 if(uInk>0.){vec3 a=uEye-vW;float f=length(a),w=.125+.001*f;vW+=vN*w*extra.x*2.*(1.-.28*vN.z)-a/f*w*.75;}
 gl_Position=uVP*vec4(vW,1);vC=color;vX=vec4(place.w,extra.yzw);}`, `
in vec3 vW,vN;in vec4 vC,vX;uniform float uInk;out vec4 o;${NIGHT}
void main(){
 if(uInk>0.){o=vec4(.09,.07,.065,1);return;}
 vec3 n=normalize(vN),v=normalize(uEye-vW);float d=dot(n,vec3(-.5,.05,.865)),jag=(vC.a-.5)*mix(.2,.5,vX.w);
 float lit=smoothstep(-.05,.05,d-.06+jag);vec3 c=pow(vC.rgb,vec3(2.2));
 c*=mix(mix(vec3(.36,.32,.42),vec3(.36,.45,.62),smoothstep(-.7,.7,n.z)),vec3(1.1,1.,.88),lit);
 c*=mix(vec3(.34,.29,.4),vec3(1),smoothstep(.05,.66,vX.x+jag*.3));
 float side=1.-max(dot(n,v),0.);c+=smoothstep(.5,.62,side*side*(.72+.4*n.z))*vec3(.25,.3,.34)*smoothstep(.1,.5,vX.x);
 c=mix(c,pow(vC.rgb,vec3(2.2)),vX.z);
 o=vec4(pow(c,vec3(1./2.2)),1);}`);
// двор и бомба: грань с рисунком или краской
const flat = prog(`
layout(location=0)in vec3 p;layout(location=1)in vec3 nn;layout(location=2)in vec2 t;
uniform mat4 uVP,uM;out vec3 vW,vN;out vec2 vT;
void main(){vW=(uM*vec4(p,1)).xyz;vN=mat3(uM)*nn;vT=t;gl_Position=uVP*vec4(vW,1);}`, `
in vec3 vW,vN;in vec2 vT;uniform sampler2D uS;uniform vec4 uC;out vec4 o;${NIGHT}
void main(){
 if(uC.a>0.){vec3 n=normalize(vN);float d=dot(n,normalize(vec3(-.4,-.25,.85)));
  float side=1.-abs(dot(n,normalize(uEye-vW)));
  vec3 c=uC.rgb*(uC.a>.9?mix(.62,1.08,smoothstep(-.1,.0,d)):1.);
  o=vec4(c+(uC.a>.9?smoothstep(.6,.75,side)*.2:0.),1);return;}
 vec4 s=texture(uS,vT);if(s.a<.5)discard;
 float sh=abs(vN.z)>.5?1.:abs(vN.x)>.5?.72:.9;
 o=vec4(s.a<.93?s.rgb*1.15:night(s.rgb*sh,vW),1);}`);

// ---------------------------------------------------------------- рисунки и модель
const bitmap = async (url) => createImageBitmap(await (await fetch(url)).blob(), { premultiplyAlpha: 'none', colorSpaceConversion: 'none' });
const texture = async (url, wrap) => {
  const t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, await bitmap(url));
  gl.generateMipmap(gl.TEXTURE_2D);
  for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, k, wrap);
  return t;
};
/// разбор картинки-модели: то же, что `Model::new` в src/clay.rs
async function model(url) {
  const img = await bitmap(url), c = new OffscreenCanvas(img.width, img.height).getContext('2d', { willReadFrequently: true });
  c.drawImage(img, 0, 0);
  const px = c.getImageData(0, 0, img.width, img.height).data, by = new Uint8Array(px.length / 4 * 3);
  for (let i = 0, j = 0; i < px.length; i += 4) { by[j++] = px[i]; by[j++] = px[i + 1]; by[j++] = px[i + 2]; }
  const dv = new DataView(by.buffer); let o = 0;
  const int = () => dv.getInt32((o += 4) - 4, true), real = () => dv.getFloat32((o += 4) - 4, true), reals = (n) => Array.from({ length: n }, real);
  const cols = (rows, wide, size, T) => {
    const out = new T(rows * wide);
    for (let k = 0; k < wide; k++) {
      let was = 0;
      for (let i = 0; i < rows; i++) { let d = 0; for (let b = 0; b < size; b++) d |= by[o + b * rows + i] << (8 * b); was = (was + d) | 0; out[i * wide + k] = was; }
      o += rows * size;
    }
    return out;
  };
  const [verts, body, bare, gun, bones, clips, seats, head, muzzle] = Array.from({ length: 9 }, int);
  const grain = real(), stride = reals(2);
  const M = { head, gun: muzzle, stride };
  M.bones = Array.from({ length: bones }, () => ({ up: Math.max(int(), 0), ear: int(), rest: reals(3) }));
  let first = 0;
  M.clips = Array.from({ length: clips }, () => { const k = { first, len: int(), loop: int(), fps: real() }; first += k.len; return k; });
  for (let s = 0; s < seats; s++) { reals(14); int(); int(); for (let k = 0; k < 2; k++) { int(); reals(7); } }
  const pos = cols(verts, 4, 2, Int16Array), nor = cols(verts, 4, 1, Int8Array), color = cols(verts, 4, 1, Uint8Array), extra = cols(verts, 4, 1, Uint8Array);
  cols(verts, 3, 1, Uint8Array);
  const bone = cols(verts, 4, 1, Uint8Array), weight = cols(verts, 4, 1, Uint8Array);
  cols(verts, 1, 4, Int32Array);
  const index = cols(body + bare + gun, 1, 4, Uint32Array).subarray(0, body + bare);
  M.anim = cols(first, bones * 7 + 3, 2, Int16Array);
  const xyz = new Float32Array(verts * 4);
  for (let v = 0; v < verts; v++) { for (let k = 0; k < 3; k++) xyz[v * 4 + k] = pos[v * 4 + k] / grain; xyz[v * 4 + 3] = pos[v * 4 + 3] / 32767; }
  // где голова: рамка всего, что целиком на кости головы
  const lo = [99, 99, 99], hi = [-99, -99, -99];
  for (let v = 0; v < verts; v++) for (let j = 0; j < 4; j++) if (bone[v * 4 + j] === head && weight[v * 4 + j] > 200) for (let k = 0; k < 3; k++) { lo[k] = Math.min(lo[k], xyz[v * 4 + k]); hi[k] = Math.max(hi[k], xyz[v * 4 + k]); }
  M.face = sub(mul(add(lo, hi), 0.5), M.bones[head].rest); M.front = (hi[1] - lo[1]) / 2; M.tall = hi[2];
  const under = (b, root) => { while (b > root) b = M.bones[b].up; return b === root; };
  M.under = under;
  const vao = (idx) => {
    const va = gl.createVertexArray(); gl.bindVertexArray(va);
    [[xyz, 4, gl.FLOAT, false], [nor, 4, gl.BYTE, true], [color, 4, gl.UNSIGNED_BYTE, true], [extra, 4, gl.UNSIGNED_BYTE, true], [bone, 4, gl.UNSIGNED_BYTE, null], [weight, 4, gl.UNSIGNED_BYTE, true]].forEach(([data, n, type, nz], i) => {
      gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW); gl.enableVertexAttribArray(i);
      if (nz === null) gl.vertexAttribIPointer(i, n, type, 0, 0); else gl.vertexAttribPointer(i, n, type, nz, 0, 0);
    });
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, idx, gl.STATIC_DRAW);
    return { va, n: idx.length };
  };
  M.full = vao(index);
  // одни лапы — то, что видно из глаз
  const arm = (v) => { let s = 0; for (let j = 0; j < 4; j++) if (under(bone[v * 4 + j], 6) || under(bone[v * 4 + j], 22)) s += weight[v * 4 + j]; return s > 250; };
  const paws = []; for (let i = 0; i < index.length; i += 3) if (arm(index[i]) && arm(index[i + 1]) && arm(index[i + 2])) paws.push(index[i], index[i + 1], index[i + 2]);
  M.paws = vao(Uint32Array.from(paws));
  return M;
}

const qm = (a, b) => [a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1], a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0], a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3], a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2]];
const qv = (q, v) => { const t = mul(cross(q, v), 2); return add(add(v, mul(t, q[3])), cross(q, t)); };
/// смесь движений [клип, кадр, вес] → повороты и места костей
function blend(M, mix) {
  const n = M.bones.length, wide = n * 7 + 3, q = Array.from({ length: n }, () => [0, 0, 0, 0]), p = Array.from({ length: n }, () => [0, 0, 0]), s = [0, 0, 0];
  const total = mix.reduce((a, m) => a + m[2], 0);
  for (const [ci, t, weight] of mix) {
    const c = M.clips[ci], tt = c.loop ? ((t % c.len) + c.len) % c.len : clamp(t, 0, c.len - 1), i = Math.min(tt | 0, c.len - 1), next = c.loop ? (i + 1) % c.len : Math.min(i + 1, c.len - 1), k = tt - i;
    for (const [row, w0] of [[i, weight / total * (1 - k)], [next, weight / total * k]]) {
      const o = (c.first + row) * wide, a = M.anim;
      for (let b = 0; b < n; b++) {
        const r = [0, 1, 2, 3].map((j) => a[o + b * 7 + j] / 32767), w = r[0] * q[b][0] + r[1] * q[b][1] + r[2] * q[b][2] + r[3] * q[b][3] < 0 ? -w0 : w0;
        for (let j = 0; j < 4; j++) q[b][j] += r[j] * w;
        for (let j = 0; j < 3; j++) p[b][j] += a[o + b * 7 + 4 + j] * 0.001 * w0;
      }
      for (let j = 0; j < 3; j++) s[j] += a[o + n * 7 + j] * 0.001 * w0;
    }
  }
  return { q: q.map((v) => { const l = Math.hypot(...v); return v.map((x) => x / l); }), p, s };
}
const AIM = 6;
/// `arms` — выше пояса держит что-то перед собой (кадр с пистолетом)
function pose(M, mix, arms) {
  const r = blend(M, mix);
  if (arms) {
    const a = blend(M, [[AIM, 0, 1]]), lift = sub(r.p[1], a.p[1]);
    r.q.forEach((_, b) => { if (b === M.gun || M.under(b, 1)) { r.q[b] = a.q[b]; r.p[b] = add(a.p[b], lift); } });
  }
  const bones = new Float32Array(512);
  M.bones.forEach(({ rest }, b) => { const t = sub(r.p[b], qv(r.q[b], rest)); bones.set(r.q[b], b * 8); bones.set(qm([...t, 0], r.q[b]).map((x) => x * 0.5), b * 8 + 4); });
  const side = 1 / Math.sqrt(r.s[0] * r.s[1]);
  return { bones, sq: [side, side * r.s[1] * r.s[1], r.s[0], r.s[2]], p: r.p };
}

// ---------------------------------------------------------------- фигуры
const mesh = (data) => {
  const va = gl.createVertexArray(); gl.bindVertexArray(va); gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(data), gl.STATIC_DRAW);
  [[3, 0], [3, 12], [2, 24]].forEach(([n, off], i) => { gl.enableVertexAttribArray(i); gl.vertexAttribPointer(i, n, gl.FLOAT, false, 32, off); });
  return { va, n: data.length / 8 };
};
const ball = [], tube = [];
for (let i = 0; i < 14; i++) for (let j = 0; j < 20; j++) {
  const p = (a, b) => { const t = a / 14 * Math.PI, f = b / 20 * 2 * Math.PI, v = [Math.sin(t) * Math.cos(f), Math.sin(t) * Math.sin(f), Math.cos(t)]; return [...v, ...v, 0, 0]; };
  for (const [a, b] of [[0, 0], [1, 0], [1, 1], [0, 0], [1, 1], [0, 1]]) ball.push(...p(i + a, j + b));
}
for (let j = 0; j < 8; j++) {
  const p = (a, z) => { const f = a / 8 * 2 * Math.PI; return [Math.cos(f), Math.sin(f), z, Math.cos(f), Math.sin(f), 0, 0, 0]; };
  for (const [a, z] of [[0, 0], [1, 0], [1, 1], [0, 0], [1, 1], [0, 1]]) tube.push(...p(j + a, z));
}
const BALL = mesh(ball), TUBE = mesh(tube);
/// `ink` > 0 — сначала тёмная оболочка чуть больше самой фигуры
function shape(m, M, rgb, a = 1) {
  gl.uniformMatrix4fv(flat.u.uM, false, M); gl.uniform4f(flat.u.uC, ...rgb, a); gl.bindVertexArray(m.va); gl.drawArrays(gl.TRIANGLES, 0, m.n);
}
const orb = (W, c, r, rgb, ink = 0.28, a = 1) => {
  const M = (k) => mm4(W, frame([k, 0, 0], [0, k, 0], [0, 0, k], c));
  if (ink) { gl.cullFace(gl.FRONT); shape(BALL, M(r + ink), INK, 0.5); gl.cullFace(gl.BACK); }
  shape(BALL, M(r), rgb, a);
};
const stick = (W, a, b, r, rgb, ink = 0.25) => {
  const d = sub(b, a), l = len(d); if (l < 0.01) return;
  const z = mul(d, 1 / l), x = norm(cross(z, Math.abs(z[2]) < 0.9 ? [0, 0, 1] : [1, 0, 0])), y = cross(z, x);
  const M = (k) => mm4(W, frame(mul(x, k), mul(y, k), d, a));
  if (ink) { gl.cullFace(gl.FRONT); shape(TUBE, M(r + ink), INK, 0.5); gl.cullFace(gl.BACK); }
  shape(TUBE, M(r), rgb);
  orb(W, b, r, rgb, ink);
};
const INK = [0.06, 0.05, 0.05], CREAM = [1, 0.97, 0.88], SHELL = [0.13, 0.2, 0.24], RED = [0.92, 0.28, 0.22], WHITE = [1, 1, 1], GOLD = [1, 0.75, 0.25];

/// поза бомбы: кадр клипа, между кадрами — плавно
function limbs(name, t) {
  const c = B.clips[name], n = c.frames.length, x = t * c.fps, i = Math.floor(x) % n, k = x - Math.floor(x), a = c.frames[i], b = c.frames[(i + 1) % n];
  return { z: lerp(a.z, b.z, k), roll: lerp(a.roll, b.roll, k), l: a.l.map((l, j) => [lerp3(l[0], b.l[j][0], k), lerp3(l[1], b.l[j][1], k)]) };
}
/// `W` — куда поставить (оси бомбы), `p` — поза, `heat` 0..1 — фитиль догорает
function drawBomb(W, p, heat, t) {
  const hot = heat > 0.75 && Math.sin(t * 25) > 0;
  p.l.forEach(([j, tip], i) => { const s = B.shoulders[i]; stick(W, s, j, B.limb, CREAM); stick(W, j, tip, B.limb, CREAM); orb(W, tip, B.limb * 1.6, CREAM, 0.25); });
  orb(W, [0, 0, 0], B.r, hot ? RED : lerp3(SHELL, [0.45, 0.12, 0.12], heat), 0.35);
  for (const s of [-1, 1]) {
    orb(W, [s * 1.5, 3.45, 0.6], 0.95, WHITE, 0.15);
    orb(W, [s * 1.4, 4.3, 0.5], 0.42, INK, 0);
    stick(W, [s * 2.7, 3.2, 2.3], [s * 0.5, 4.05, 1.25], 0.3, RED, 0);
  }
  const mouth = [[-1.7, 3.55, -1.5], [-0.85, 3.85, -1], [0, 3.95, -1.55], [0.85, 3.85, -1], [1.7, 3.55, -1.5]];
  for (let i = 1; i < 5; i++) stick(W, mouth[i - 1], mouth[i], 0.22, CREAM, 0);
  stick(W, [0, 0, 3.6], [0, 0, 5], 1.3, [0.5, 0.55, 0.57]);
  const tip = [2.2 * (1 - heat), 0, 6.4 + 0.6 * (1 - heat)];
  stick(W, [0, 0, 5], [0.6 * (1 - heat), 0, 6.3], 0.28, CREAM, 0.15); stick(W, [0.6 * (1 - heat), 0, 6.3], tip, 0.28, CREAM, 0.15);
  for (let i = 0; i < 5; i++) { const a = t * 17 + i * 1.3, r = 0.6 + ((t * 9 + i * 0.37) % 1); stick(W, tip, add(tip, [Math.cos(a) * r, Math.sin(a * 1.7) * r, Math.sin(a) * r]), 0.16, i % 2 ? GOLD : CREAM, 0); }
  orb(W, tip, 0.55, GOLD, 0, 0.5);
}

// ---------------------------------------------------------------- двор
const HX = 180, HY = 120;
/// [середина x, y, полуширина x, y, высота, рисунок]
const WALL = [1315, 479, 1635, 743], LIT = [985, 479, 1305, 743], TV = [1645, 479, 1965, 743], TIN = [809, 1713, 1081, 1881];
const GATE = [1605, 1519, 1877, 1687], BLUE = [559, 1713, 799, 1881], BLOCK = [5, 2201, 373, 2293], TOP = [5, 479, 485, 751];
const boxes = [
  [-95, 62, 40, 4, 30, GATE], [-131, 36, 4, 30, 30, BLUE], [95, -62, 40, 4, 30, BLUE], [131, -36, 4, 30, 30, GATE],
  [0, 32, 36, 3, 9, BLOCK], [0, -32, 36, 3, 9, BLOCK], [0, 0, 12, 10, 26, TIN],
  ...[[0, 84], [0, -84], [-135, -40], [135, 40], [-80, -84], [80, 84], [-60, 8], [60, -8]].map(([x, y]) => [x, y, 6, 6, 28, BLOCK]),
];
function yard() {
  const d = [], g = [];
  const quad = (out, pts, n, uv) => { for (const i of [0, 1, 2, 0, 2, 3]) out.push(...pts[i], ...n, ...uv[i]); };
  const cut = ([x0, y0, x1, y1], k = 1) => [[(x0 + 1) / 2048, (y1 - 1) / 2432], [(x0 + 1 + (x1 - x0 - 2) * k) / 2048, (y1 - 1) / 2432], [(x0 + 1 + (x1 - x0 - 2) * k) / 2048, (y0 + 1) / 2432], [(x0 + 1) / 2048, (y0 + 1) / 2432]];
  /// стена от a к b, рисунок повторяется кусками
  const wall = (a, b, h, n, c) => {
    const l = Math.hypot(b[0] - a[0], b[1] - a[1]), w = h * (c[2] - c[0]) / (c[3] - c[1]), m = Math.max(1, Math.round(l / w));
    for (let i = 0; i < m; i++) { const p = [lerp(a[0], b[0], i / m), lerp(a[1], b[1], i / m)], q = [lerp(a[0], b[0], (i + 1) / m), lerp(a[1], b[1], (i + 1) / m)]; quad(d, [[...p, 0], [...q, 0], [...q, h], [...p, h]], n, cut(c)); }
  };
  for (const [x, y, hx, hy, h, c] of boxes) {
    const [l, r, f, b] = [x - hx, x + hx, y - hy, y + hy];
    wall([l, f], [r, f], h, [0, -1, 0], c); wall([r, b], [l, b], h, [0, 1, 0], c); wall([r, f], [r, b], h, [1, 0, 0], c); wall([l, b], [l, f], h, [-1, 0, 0], c);
    quad(d, [[l, f, h], [r, f, h], [r, b, h], [l, b, h]], [0, 0, 1], cut(TOP, 0.3));
  }
  // дома по краям
  for (const [a, b, n] of [[[-HX, HY], [HX, HY], [0, -1, 0]], [[HX, -HY], [-HX, -HY], [0, 1, 0]], [[HX, HY], [HX, -HY], [-1, 0, 0]], [[-HX, -HY], [-HX, HY], [1, 0, 0]]]) {
    const m = 9, c = [WALL, LIT, WALL, TV];
    for (let i = 0; i < m; i++) for (let j = 0; j < 2; j++) {
      const p = [lerp(a[0], b[0], i / m), lerp(a[1], b[1], i / m)], q = [lerp(a[0], b[0], (i + 1) / m), lerp(a[1], b[1], (i + 1) / m)];
      quad(d, [[...p, j * 34], [...q, j * 34], [...q, j * 34 + 34], [...p, j * 34 + 34]], n, cut(c[(i * 3 + j) % 4]));
    }
  }
  quad(g, [[-HX, -HY, 0], [HX, -HY, 0], [HX, HY, 0], [-HX, HY, 0]], [0, 0, 1], [[0, 0], [6, 0], [6, 4], [0, 4]]);
  return [mesh(d), mesh(g)];
}
const solid = (x, y, r, tall = 0) => boxes.some(([bx, by, hx, hy, h]) => h > tall && Math.abs(x - bx) < hx + r && Math.abs(y - by) < hy + r);
/// кружок не заходит в коробки и за забор
function walk(p, dx, dy, r) {
  const x = clamp(p[0] + dx, -HX + r, HX - r); if (!solid(x, p[1], r)) p[0] = x;
  const y = clamp(p[1] + dy, -HY + r, HY - r); if (!solid(p[0], y, r)) p[1] = y;
}
// путь бомбы: волна по клеткам от игрока
const CELL = 8, CW = HX * 2 / CELL, CH = HY * 2 / CELL;
const cellOf = (p) => clamp((p[0] + HX) / CELL | 0, 0, CW - 1) + CW * clamp((p[1] + HY) / CELL | 0, 0, CH - 1);
const centre = (i) => [(i % CW + 0.5) * CELL - HX, ((i / CW | 0) + 0.5) * CELL - HY];
const shut = Array.from({ length: CW * CH }, (_, i) => solid(...centre(i), 3));
const around = (i) => { const x = i % CW, y = i / CW | 0, out = []; for (const [a, b] of [[1, 0], [-1, 0], [0, 1], [0, -1], [1, 1], [-1, 1], [1, -1], [-1, -1]]) { const u = x + a, v = y + b; if (u >= 0 && v >= 0 && u < CW && v < CH && !shut[u + v * CW] && !(a && b && (shut[u + y * CW] || shut[x + v * CW]))) out.push(u + v * CW); } return out; };
function route(from, to) {
  const clear = (a, b) => { const n = Math.ceil(Math.hypot(b[0] - a[0], b[1] - a[1]) / 3); for (let i = 1; i <= n; i++) if (solid(lerp(a[0], b[0], i / n), lerp(a[1], b[1], i / n), 3.5)) return false; return true; };
  if (clear(from, to)) return to;
  const dist = new Int16Array(CW * CH).fill(-1), goal = cellOf(to), q = [goal]; dist[goal] = 0;
  for (let k = 0; k < q.length; k++) for (const j of around(q[k])) if (dist[j] < 0) { dist[j] = dist[q[k]] + 1; q.push(j); }
  const near = around(cellOf(from)).filter((j) => dist[j] >= 0).sort((a, b) => dist[a] - dist[b]);
  return near.length ? centre(near[0]) : to;
}
const blocked = (a, b) => { for (let i = 1; i < 20; i++) if (solid(lerp(a[0], b[0], i / 20), lerp(a[1], b[1], i / 20), 0, 12)) return true; return false; };

// ---------------------------------------------------------------- звук: тиканье и топот слышно с той стороны
let ac;
function click(freq, vol, pan = 0, dur = 0.04) {
  if (mute || !ac) return;
  const o = ac.createOscillator(), g = ac.createGain(), s = ac.createStereoPanner();
  o.type = 'square'; o.frequency.value = freq; s.pan.value = clamp(pan, -1, 1);
  g.gain.setValueAtTime(vol, ac.currentTime); g.gain.exponentialRampToValueAtTime(0.001, ac.currentTime + dur);
  o.connect(g).connect(s).connect(ac.destination); o.start(); o.stop(ac.currentTime + dur);
}

// ---------------------------------------------------------------- состояние и правила
let me, bomb, time = 0, fps1 = true, lmb = false, fired = false, burning = true;
const keys = new Set();
const reset = () => {
  me = { p: [-40, -62], yaw: Math.PI / 2, pitch: -0.05, step: 0, stam: N.stamina, speed: 0, out: 0, tired: false };
  bomb = { s: 'hunt', t: 0, p: [-40, 14], z: 0, v: [0, 0, 0], yaw: -Math.PI / 2, fuse: N.fuse, ignore: 0.6, rip: 0, tick: 0, step: 0, popped: 0, goal: [0, 0], think: 0 };
};
const to = (s) => { bomb.s = s; bomb.t = 0; };
const fwd = () => [Math.cos(me.yaw), Math.sin(me.yaw), 0];
const held = () => ['face', 'hand'].includes(bomb.s);
/// слева или справа звук, −1..1
const panOf = (p) => { const d = norm([p[0] - me.p[0], p[1] - me.p[1], 0]); return dot(d, [Math.sin(me.yaw), -Math.cos(me.yaw), 0]); };
const loud = (p) => clamp(1 - Math.hypot(p[0] - me.p[0], p[1] - me.p[1]) / 260, 0.15, 1);

function boom() {
  const near = Math.hypot(bomb.p[0] - me.p[0], bomb.p[1] - me.p[1]) < 28;
  if (held() || near) me.out = 2.2;
  bomb.boom = [...bomb.p, held() ? 20 : 6]; to('gone');
  for (let i = 0; i < 12; i++) click(40 + Math.random() * 120, 0.25, panOf(bomb.p), 0.5);
}

function tick(dt) {
  time += dt;
  if (me.out > 0) { me.out -= dt; bomb.t += dt; if (me.out <= 0) reset(); return; }
  if (bomb.s === 'gone') { bomb.t += dt; if (bomb.t > 2) reset(); }
  // ---- я
  const f = (keys.has('KeyW') ? 1 : 0) - (keys.has('KeyS') ? 1 : 0), r = (keys.has('KeyD') ? 1 : 0) - (keys.has('KeyA') ? 1 : 0);
  me.yaw += ((keys.has('ArrowLeft') ? 1 : 0) - (keys.has('ArrowRight') ? 1 : 0)) * 2.4 * dt;
  const shift = keys.has('ShiftLeft') || keys.has('ShiftRight');
  if (me.stam <= 0) me.tired = true;
  if (me.stam > N.stamina * 0.4) me.tired = false;
  const sprint = shift && f > 0 && !me.tired && bomb.s !== 'face';
  me.stam = clamp(me.stam + (sprint ? -dt : dt * 0.6), 0, N.stamina);
  const l = Math.hypot(f, r) || 1, v = N.walk * (sprint ? N.sprint : 1) * (bomb.s === 'face' ? (lmb ? 0.45 : 0.75) : 1);
  const dx = (Math.cos(me.yaw) * f + Math.sin(me.yaw) * r) / l * v * dt, dy = (Math.sin(me.yaw) * f - Math.cos(me.yaw) * r) / l * v * dt;
  const was = [...me.p]; walk(me.p, dx, dy, 5);
  me.speed = Math.hypot(me.p[0] - was[0], me.p[1] - was[1]) / Math.max(dt, 1e-3);
  me.step += me.speed * dt / model_.stride[0] / 1.45;
  const click1 = fired; fired = false;
  // ---- бомба
  const b = bomb; if (b.s === 'gone') return;
  b.t += dt; b.ignore -= dt;
  if (burning) b.fuse -= dt; else b.fuse = Math.max(b.fuse, N.fuse * 0.6);
  b.tick -= dt;
  if (b.tick <= 0) { b.tick = 0.14 + 0.85 * clamp(b.fuse / N.fuse); click(1500, 0.05 * loud(b.p), panOf(b.p)); }
  const d = [me.p[0] - b.p[0], me.p[1] - b.p[1]], dist = Math.hypot(...d);
  const face = (yaw) => { b.yaw += Math.atan2(Math.sin(yaw - b.yaw), Math.cos(yaw - b.yaw)) * clamp(dt * 12); };
  if (b.s === 'hunt') {
    b.think -= dt;
    if (b.think <= 0) { b.think = 0.15; b.goal = route(b.p, me.p); }
    const g = [b.goal[0] - b.p[0], b.goal[1] - b.p[1]], gl_ = Math.hypot(...g) || 1;
    const sp = N.walk * N.bomb * (1 + 0.25 * clamp(1 - b.fuse / N.fuse));
    if (b.ignore <= 0) {
      walk(b.p, g[0] / gl_ * sp * dt, g[1] / gl_ * sp * dt, 3.5); face(Math.atan2(g[1], g[0]));
      const s0 = b.step; b.step += sp * dt / 14;
      if (Math.floor(b.step * 2) !== Math.floor(s0 * 2)) click(110, 0.12 * loud(b.p), panOf(b.p));
      if (dist < N.leapFrom && !blocked(b.p, me.p)) { to('crouch'); click(500, 0.1, panOf(b.p), 0.2); }
    }
  } else if (b.s === 'crouch') {
    face(Math.atan2(d[1], d[0]));
    if (b.t >= N.crouch) { b.from = [...b.p]; b.aim = [me.p[0] + d[0] / (dist || 1) * 3, me.p[1] + d[1] / (dist || 1) * 3]; to('leap'); }
  } else if (b.s === 'leap') {
    const k = clamp(b.t / N.leapT), x = lerp(b.from[0], b.aim[0], k), y = lerp(b.from[1], b.aim[1], k);
    if (!solid(x, y, 2, 12)) b.p = [x, y];
    b.z = Math.sin(k * Math.PI * 0.7) * 18;
    if (k > 0.45 && Math.hypot(me.p[0] - b.p[0], me.p[1] - b.p[1]) < 8) { to('face'); b.rip = 0; b.popped = 0; click(90, 0.3, 0, 0.18); }
    else if (k >= 1) { to('daze'); b.z = 0; b.short = 0.5; }
  } else if (b.s === 'face') {
    b.p = [me.p[0], me.p[1]];
    b.rip = clamp(b.rip + (lmb ? dt : -dt * 2.5) / N.rip);
    const popped = Math.floor(clamp(b.rip * 1.15) * 4);
    if (popped > b.popped) click(220 + popped * 90, 0.2, popped % 2 ? 0.5 : -0.5, 0.08);
    b.popped = popped;
    if (b.rip >= 1) { to('hand'); lmb = false; click(700, 0.2, 0, 0.12); }
  } else if (b.s === 'hand') {
    b.p = [me.p[0], me.p[1]];
    if (click1 && b.t > 0.15) {
      const c = fwd(), from = add([me.p[0], me.p[1], 17], mul(c, 9));
      if (!solid(from[0], from[1], 3, 17)) b.p = [from[0], from[1]];
      b.z = 17; b.v = [c[0] * N.throwV, c[1] * N.throwV, N.throwUp + Math.sin(me.pitch) * N.throwV];
      to('fly'); click(300, 0.1, 0, 0.15);
    }
  } else if (b.s === 'fly') {
    b.v[2] -= 150 * dt;
    for (const i of [0, 1]) {
      const n = [b.p[0], b.p[1]]; n[i] += b.v[i] * dt;
      if (Math.abs(n[i]) > (i ? HY : HX) - 4 || solid(n[0], n[1], 3, b.z)) b.v[i] *= -0.4; else b.p = n;
    }
    b.z += b.v[2] * dt;
    // на низкой стенке не застревает: соскальзывает
    if (b.z <= (solid(b.p[0], b.p[1], 0) ? 9 : 0) && b.v[2] < 0) {
      if (solid(b.p[0], b.p[1], 3)) { b.z = 9; b.v = [0, b.p[1] > 0 ? 40 : -40, 20]; b.p[1] += Math.sign(b.v[1]) * 2; }
      else { b.z = 0; to('daze'); b.short = N.daze; b.ignore = N.ignore; click(70, 0.3, panOf(b.p), 0.2); }
    }
  } else if (b.s === 'daze' && b.t >= b.short) { to('hunt'); }
  if (b.fuse <= 0) boom();
}

// ---------------------------------------------------------------- картинка
const [sheet, ground] = [await texture(A.sheet, gl.CLAMP_TO_EDGE), await texture(A.ground, gl.REPEAT)];
const model_ = await model(A.enot), [walls, floor] = yard();
reset();
const RUN = 1, IDLE = 0;

/// всё, что нужно знать о бомбе в этом кадре: где она и в какой позе
function place(P, camM) {
  const b = bomb, M = model_, z = (yaw, o) => frame([Math.sin(yaw), -Math.cos(yaw), 0], [Math.cos(yaw), Math.sin(yaw), 0], [0, 0, 1], o);
  const fp = fps1 && held();
  if (b.s === 'face' || b.s === 'hand') {
    // оси головы: из первого лица — камера, из третьего — голова енота
    const c = fwd(), right = [Math.sin(me.yaw), -Math.cos(me.yaw), 0];
    const head = fp ? camM : (() => {
      const W = z(me.yaw, [me.p[0], me.p[1], 0]), h = at(W, add(P.p[M.head], M.face));
      return frame(right, c, [0, 0, 1], h);
    })();
    // в осях головы: x вправо, y вперёд, z вверх
    const on = fp ? [0, 6.3, -0.4] : [0, M.front + 2.4, 0];
    const hand = fp ? [3.2, 15, -5.5] : [1, 11, -5];
    if (b.s === 'hand') {
      const o = at(head, add(hand, [Math.sin(time * 23) * 0.25, 0, Math.cos(time * 19) * 0.25]));
      return { W: frame(mul(right, -1), mul(c, -1), [0, 0, 1], o), pose: limbs('kick', time), head, fp };
    }
    const k = b.rip, eased = k * k, shake = lmb ? 0.35 : 0.08;
    const o = add(lerp3(on, hand, eased), [Math.sin(time * 41) * shake, 0, Math.cos(time * 37) * shake]);
    const W = frame([-1, 0, 0], [0, -1, 0], [0, 0, 1], o);   // морда к жертве
    const hug = limbs('cling', time), kick = limbs('kick', time);
    // пока лапа держится, кончик остаётся на голове, а сама она тянется; отпускают по одной
    const l = hug.l.map(([j, tip], i) => {
      if ([2, 0, 3, 1].indexOf(i) < b.popped) return kick.l[i];
      const anchor = add(on, [-tip[0], -tip[1], tip[2]]);   // в осях головы
      const stretched = [-(anchor[0] - o[0]), -(anchor[1] - o[1]), anchor[2] - o[2]];
      const mid = lerp3(j, mul(add(B.shoulders[i], stretched), 0.5), clamp(k * 1.6));
      return [mid, stretched];
    });
    return { W: mm4(head, W), pose: { l }, head, fp };
  }
  const name = { hunt: b.ignore > 0 ? 'idle' : 'run', crouch: 'crouch', leap: 'leap', fly: 'kick', daze: 'daze' }[b.s];
  if (!name) return null;
  const p = limbs(name, b.s === 'hunt' && b.ignore <= 0 ? b.step * 4 / B.clips.run.fps : time);
  let W = z(b.yaw, [b.p[0], b.p[1], b.z + (b.s === 'fly' ? 4 : p.z)]);
  if (p.roll) { const c = Math.cos(p.roll), s = Math.sin(p.roll); W = mm4(W, frame([c, 0, -s], [0, 1, 0], [s, 0, c], [0, 0, 0])); }
  if (b.s === 'fly') { const a = b.t * 14, c = Math.cos(a), s = Math.sin(a); W = mm4(W, frame([1, 0, 0], [0, c, s], [0, -s, c], [0, 0, 0])); }
  return { W, pose: p, fp: false };
}

function drawClay(part, W, P, VP, eye) {
  gl.useProgram(clay.p); gl.bindVertexArray(part.va);
  gl.uniform4fv(clay.u.uB, P.bones); gl.uniform4fv(clay.u.uSq, P.sq); gl.uniformMatrix4fv(clay.u.uM, false, W); gl.uniformMatrix4fv(clay.u.uVP, false, VP); gl.uniform3fv(clay.u.uEye, eye);
  for (const ink of [1, 0]) { gl.cullFace(ink ? gl.FRONT : gl.BACK); gl.uniform1f(clay.u.uInk, ink); gl.drawElements(gl.TRIANGLES, part.n, gl.UNSIGNED_INT, 0); }
}

function draw() {
  const dpr = Math.min(devicePixelRatio, 2), w = Math.round(cv.clientWidth * dpr), h = Math.round(cv.clientHeight * dpr);
  if (cv.width !== w || cv.height !== h) { cv.width = w; cv.height = h; }
  gl.viewport(0, 0, w, h); gl.clearColor(0.055, 0.11, 0.14, 1); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
  gl.enable(gl.DEPTH_TEST); gl.enable(gl.CULL_FACE);
  const M = model_, look = [Math.cos(me.yaw) * Math.cos(me.pitch), Math.sin(me.yaw) * Math.cos(me.pitch), Math.sin(me.pitch)];
  const headZ = M.bones[M.head].rest[2] + M.face[2];
  let eye, dir = look;
  if (fps1) {
    const bob = Math.abs(Math.sin(me.step * Math.PI * 2)) * (me.speed > 5 ? 0.8 : 0);
    eye = [me.p[0], me.p[1], headZ + bob];
  } else {
    const t = [me.p[0] + Math.sin(me.yaw) * 7, me.p[1] - Math.cos(me.yaw) * 7, headZ + 8];
    let back = 8; while (back < 46) { const p = sub(t, mul(look, back + 3)); if (solid(p[0], p[1], 1, p[2]) || Math.abs(p[0]) > HX - 2 || Math.abs(p[1]) > HY - 2) break; back += 2; }
    eye = sub(t, mul(look, back)); eye[2] = Math.max(eye[2], 3);
  }
  const V = view(eye, dir), VP = mm4(persp(fps1 ? 1.3 : 1.05, w / h, 0.8, 900), V);
  // оси камеры: x вправо, y вперёд, z вверх
  const camM = frame([V[0], V[4], V[8]], dir, [V[1], V[5], V[9]], eye);

  gl.useProgram(flat.p); gl.uniformMatrix4fv(flat.u.uVP, false, VP); gl.uniform3fv(flat.u.uEye, eye);
  const I = frame([1, 0, 0], [0, 1, 0], [0, 0, 1], [0, 0, 0]);
  gl.disable(gl.CULL_FACE);
  gl.bindTexture(gl.TEXTURE_2D, sheet); shape(walls, I, [0, 0, 0], 0);
  gl.bindTexture(gl.TEXTURE_2D, ground); shape(floor, I, [0, 0, 0], 0);
  gl.enable(gl.CULL_FACE);
  // тени-кружки
  const shadow = (p, r) => shape(BALL, frame([r, 0, 0], [0, r, 0], [0, 0, 0.15], [p[0], p[1], 0.15]), [0.03, 0.05, 0.06], 0.5);
  shadow(me.p, 6); if (!held() && bomb.s !== 'gone') shadow(bomb.p, 4);

  const run = clamp(me.speed / N.walk), mix = [[IDLE, time * M.clips[IDLE].fps, 1.001 - run], [RUN, me.step * M.clips[RUN].len, run]];
  const P = pose(M, mix, held() && !(bomb.s === 'face' && !lmb && bomb.rip === 0));
  if (!fps1) drawClay(M.full, frame([Math.sin(me.yaw), -Math.cos(me.yaw), 0], [Math.cos(me.yaw), Math.sin(me.yaw), 0], [0, 0, 1], [me.p[0], me.p[1], 0]), P, VP, eye);

  const b = place(P, camM), heat = clamp(1 - bomb.fuse / N.fuse);
  if (b) {
    // то, что у самых глаз, рисуем поверх стен
    if (b.fp) gl.clear(gl.DEPTH_BUFFER_BIT);
    gl.useProgram(flat.p); drawBomb(b.W, b.pose, heat, time);
    if (b.fp && (bomb.s === 'hand' || bomb.rip > 0)) {
      // свои лапы: ставим так, чтобы хват оказался под бомбой
      const AP = pose(M, [[IDLE, 0, 1]], true), grip = AP.p[M.gun], o = at(b.W, [0, 0, -3]);
      const W = frame(camM.slice(0, 3), camM.slice(4, 7), camM.slice(8, 11), o);
      W.set(sub(o, sub(at(W, grip), o)), 12);
      drawClay(M.paws, W, AP, VP, eye);
    }
  }
  if (bomb.s === 'gone' && bomb.boom) {
    gl.useProgram(flat.p);
    const [x, y, z] = bomb.boom, k = clamp(bomb.t * 2.5);
    if (k < 1) for (let i = 0; i < 26; i++) { const a = i * 2.4, u = (i % 7) / 6 * 2 - 1; orb(I, [x + Math.cos(a) * 26 * k, y + Math.sin(a) * 26 * k, z + u * 16 * k], 5 * (1 - k), i % 3 ? GOLD : RED, 0.4, 0.5); }
  }
  drawMini();
  const shade = document.getElementById('shade');
  shade.style.background = me.out > 0 || (bomb.s === 'gone' && bomb.t < 0.15) ? `rgba(255,${me.out > 0 ? 70 : 220},60,${me.out > 0 ? clamp(me.out - 1.2, 0.25, 0.9) : 0.5})`
    : me.tired ? `radial-gradient(transparent ${45 + Math.sin(time * 9) * 7}%, #000b)` : 'none';
}

/// мини-карта: только стены и ты
function drawMini() {
  mm.hidden = !fps1;
  const c = mm.getContext('2d'), k = mm.width / (HX * 2);
  c.clearRect(0, 0, mm.width, mm.height);
  const X = (x) => (x + HX) * k, Y = (y) => (HY - y) * k;
  for (const [x, y, hx, hy, h] of boxes) { c.fillStyle = h < 12 ? '#ff6c2e' : '#bad0cc'; c.fillRect(X(x - hx), Y(y + hy), hx * 2 * k, Math.max(hy * 2 * k, 3)); }
  c.save(); c.translate(X(me.p[0]), Y(me.p[1])); c.rotate(-me.yaw); c.fillStyle = '#ffbf42';
  c.beginPath(); c.moveTo(9, 0); c.lineTo(-6, 6); c.lineTo(-3, 0); c.lineTo(-6, -6); c.fill(); c.restore();
}

// ---------------------------------------------------------------- ввод
let active = false;
const box = cv.parentElement;
const wake = () => { active = true; box.classList.add('on'); if (!mute) ac ??= new AudioContext(); };
cv.addEventListener('mousedown', (e) => {
  e.preventDefault(); wake();
  if (document.pointerLockElement !== cv) Promise.resolve(cv.requestPointerLock?.()).catch(() => {});
  if (e.button === 0) { lmb = true; fired = true; }
});
addEventListener('mouseup', (e) => { if (e.button === 0) lmb = false; });
cv.addEventListener('contextmenu', (e) => e.preventDefault());
addEventListener('mousemove', (e) => {
  if (document.pointerLockElement !== cv && !(active && e.buttons & 2)) return;
  me.yaw -= e.movementX * 0.0026; me.pitch = clamp(me.pitch - e.movementY * 0.0022, -0.8, 0.6);
});
addEventListener('mousedown', (e) => { if (!box.contains(e.target)) { active = false; box.classList.remove('on'); keys.clear(); } });
addEventListener('keydown', (e) => {
  if (!active) return;
  if (/^(Key[WASDVRFT]|Arrow|Shift|Space)/.test(e.code)) e.preventDefault();
  keys.add(e.code);
  if (e.repeat) return;
  if (e.code === 'KeyV') fps1 = !fps1;
  if (e.code === 'KeyR') reset();
  if (e.code === 'KeyF') { to('face'); bomb.rip = 0; bomb.popped = 0; bomb.z = 0; bomb.fuse = N.fuse; }
  if (e.code === 'KeyT') burning = !burning;
});
addEventListener('keyup', (e) => keys.delete(e.code));
addEventListener('blur', () => { keys.clear(); lmb = false; });
for (const i of document.querySelectorAll('[data-num]')) {
  const out = i.nextElementSibling; i.value = N[i.dataset.num]; out.textContent = i.value;
  i.oninput = () => { N[i.dataset.num] = +i.value; out.textContent = i.value; };
}

let last = performance.now(), seen = true;
new IntersectionObserver(([e]) => { seen = e.isIntersecting; }).observe(cv);
const loop = (now) => { const dt = Math.min((now - last) / 1000, 0.05); last = now; if (seen) { tick(dt); draw(); } requestAnimationFrame(loop); };
requestAnimationFrame(loop);
box.classList.add('ready');
// для проверки из консоли
window.PETARDA = { get me() { return me; }, get bomb() { return bomb; }, tick, draw, keys, hold: (v) => { lmb = v; }, click: () => { fired = true; }, view: (v) => { fps1 = v; } };
})().catch((e) => { document.getElementById('play').replaceWith('Демо не запустилось: ' + e.message); console.error(e); });
