// Чушпаны и шапки из tools/cast — в игру: краска запечена в вершины, движения — в кадры костей (их читает src/clay.rs).
//   GAME=1 node tools/cast.mjs all && node tools/cast-game.mjs
// Числа лежат картинками assets/art/clay/*.png (по три байта на точку): так их грузят и жмут те же, кто рисунки, и в браузере тоже.
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import zlib from 'node:zlib';
import { fileURLToPath } from 'node:url';

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..'), dir = path.join(root, 'target/cast/game'), out = path.join(root, 'assets/art/clay');
const CHROME = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';

/// Сколько треугольников остаётся издали: у чушпана с пистолетом, у шапки.
const FAR = [16000, 4500];

/// Работает на странице: там и краска (GLSL), и повадки.
async function bake(i, isHat) {
  const who = isHat ? CAPS[i + 1] : RIGS[i];
  await who.load();
  const { mesh, glsl } = who, m = mesh.raw, n = m.pos.length / 4, { low, high, lift } = mesh.legs;
  // ---- краска: у каждой вершины среднее по треугольникам вокруг неё
  const W = 512, H = Math.ceil(n / W), at = new Uint32Array(n + 1), tri = new Uint32Array(m.index.length);
  for (const v of m.index) at[v + 1]++;
  for (let v = 0; v < n; v++) at[v + 1] += at[v];
  const fill = at.slice(); m.index.forEach((v, k) => { tri[fill[v]++] = k; });
  const V = `#version 300 es
layout(location=0) in vec3 aRest;layout(location=1) in vec3 aN;layout(location=2) in vec3 aF;layout(location=3) in vec4 aX;layout(location=4) in float aMat;
out vec3 vRest,vNor,vFlow,vPos;out vec2 vAux;out float vAo,vDent;out vec4 vSun;flat out int vMat;out float vTorn;
void main(){vRest=aRest;vPos=aRest;vNor=aN;vFlow=aF;vAux=aX.xy;vAo=aX.z;vDent=aX.w;vMat=int(aMat+.5);vSun=vec4(0);vTorn=1.;
 vec2 p=vec2(gl_VertexID%${W},gl_VertexID/${W});gl_PointSize=1.;gl_Position=vec4((p+.5)/vec2(${W},${H})*2.-1.,0,1);}`;
  const F = HEAD + 'float shade(vec4 s){return 1.;}' + BRUSH.replace('out vec4 o;', 'layout(location=0) out vec4 o;layout(location=1) out vec4 o2;') + glsl.common + glsl.paint + glsl.pen + `
void main(){q=vRest;n=normalize(vNor);v=n;f=normalize(vFlow+vec3(1e-5));aux=vAux;ao=vAo;dent=vDent;mat=vMat;n1=noise(q*2.3);n2=noise(q*9.);
 if(!paint())plain();
 if(!done){ink=max(ink,ss(fold.x,fold.y,-dent+(h-.5)*foldH)*foldK*.93);c*=1.+.3*ss(.06,.3,dent)*ridge;}
 float w=.72+.62*noise(q*.55);if(mat==24||mat==22)w*=.6;if(mat==21)w*=.85;if(mat==23)w=.3;w=pen(q,mat,w*.135)/.135;
 if(${(glsl.furry ?? []).map((k) => `mat==${k}`).join('||') || 'false'})w*=1.+pow(noise(q*4.3),3.)*1.6;
 o=vec4(mix(max(c,0.),INK,clamp(ink,0.,1.)),h);o2=vec4(max(w,0.),gloss,done?1.:0.,fur?1.:0.);}`;
  if (!gl.getExtension('EXT_color_buffer_float')) throw new Error('нет EXT_color_buffer_float');
  const pr = program(V, F), fbo = gl.createFramebuffer(), tex = [0, 1].map(() => gl.createTexture());
  gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
  tex.forEach((t, k) => { gl.bindTexture(gl.TEXTURE_2D, t); gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA32F, W, H); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0 + k, gl.TEXTURE_2D, t, 0); });
  gl.drawBuffers([gl.COLOR_ATTACHMENT0, gl.COLOR_ATTACHMENT1]);
  const sum = new Float32Array(n * 9), shut = new Float32Array(n * 3), seed = (() => { let s = 7; return () => (s = (s * 16807) % 2147483647) / 2147483647; })();
  const A = [3, 3, 3, 4, 1].map((k) => new Float32Array(n * k));
  for (let pass = 0; pass < 24; pass++) {
    const mine = new Float32Array(n);
    for (let v = 0; v < n; v++) {
      const deg = at[v + 1] - at[v], k = tri[at[v] + floor(seed() * deg)], base = k - k % 3, r = sqrt(seed()), s = seed(), w = [1 - r, r * (1 - s), r * s];
      mine[v] = w[0];
      A[4][v] = m.nor[v * 4 + 3];
      for (let c = 0; c < 3; c++) {
        const u = m.index[base + (k % 3 + c) % 3] * 4, g = w[c];
        for (let d = 0; d < 3; d++) { let p = m.pos[u + d] / mesh.grain; if (d === 2 && lift && A[4][v] < 25.5) p -= lift * clamp((p - low) / (high + lift - low)); A[0][v * 3 + d] += p * g; A[1][v * 3 + d] += m.nor[u + d] * g; A[2][v * 3 + d] += m.flow[u + d] * g; }
        A[3][v * 4] += m.aux[u / 2] / 3000 * g; A[3][v * 4 + 1] += m.aux[u / 2 + 1] / 3000 * g; A[3][v * 4 + 2] += m.pos[u + 3] / 32767 * g; A[3][v * 4 + 3] += m.flow[u + 3] / 254 * g;
      }
    }
    const vao = vaoOf(() => A.forEach((a, k) => { buffer(a); gl.enableVertexAttribArray(k); gl.vertexAttribPointer(k, a.length / n, gl.FLOAT, false, 0, 0); }));
    gl.useProgram(pr.p); gl.bindVertexArray(vao); gl.viewport(0, 0, W, H); gl.disable(gl.SCISSOR_TEST); gl.disable(gl.DEPTH_TEST); gl.disable(gl.BLEND);
    gl.uniform3f(pr.u.uGaze, 0, 0, 0); gl.uniform3f(pr.u.uGun, 0, 0, 0); gl.uniform3f(pr.u.uEye, 0, 90, 20); gl.uniform3f(pr.u.uKey, 0.5, 0.6, 0.7);
    // то же с закрытыми глазами: цвет век
    gl.uniform3f(pr.u.uGaze, 0, 0, 1); gl.drawArrays(gl.POINTS, 0, n);
    { const px = new Float32Array(W * H * 4); gl.readBuffer(gl.COLOR_ATTACHMENT0); gl.readPixels(0, 0, W, H, gl.RGBA, gl.FLOAT, px); for (let v = 0; v < n; v++) for (let c = 0; c < 3; c++) shut[v * 3 + c] += px[v * 4 + c] * mine[v]; }
    gl.uniform3f(pr.u.uGaze, 0, 0, 0); gl.drawArrays(gl.POINTS, 0, n);
    [0, 1].forEach((k) => {
      const px = new Float32Array(W * H * 4); gl.readBuffer(gl.COLOR_ATTACHMENT0 + k); gl.readPixels(0, 0, W, H, gl.RGBA, gl.FLOAT, px);
      for (let v = 0; v < n; v++) for (let c = 0; c < 4; c++) sum[v * 9 + k * 4 + c] += px[v * 4 + c] * mine[v];
    });
    for (let v = 0; v < n; v++) sum[v * 9 + 8] += mine[v];
    A.forEach((a) => a.fill(0)); gl.deleteVertexArray(vao);
  }
  gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  if (gl.getError()) throw new Error('краска не запеклась');
  const color = new Uint8Array(n * 4), extra = new Uint8Array(n * 4), lid = new Uint8Array(n * 3), u8 = (x) => Math.round(clamp(x) * 255);
  for (let v = 0; v < n; v++) for (let c = 0; c < 4; c++) { const a = sum[v * 9 + c] / sum[v * 9 + 8], b = sum[v * 9 + 4 + c] / sum[v * 9 + 8]; color[v * 4 + c] = u8(c < 3 ? a ** (1 / 2.2) : a); extra[v * 4 + c] = u8(c ? b : b / 2); if (c < 3) lid[v * 3 + c] = u8((shut[v * 3 + c] / sum[v * 9 + 8]) ** (1 / 2.2)) - color[v * 4 + c]; }
  // ---- треугольники: тело, что прячется под шапкой, пистолет
  const groups = [[], [], []];
  for (const d of mesh.draws) for (let k = d.first; k < d.first + d.count; k++) { groups[d.gun ? 2 : d.bare ? 1 : 0].push(m.index[k]); if (!d.ink) extra[m.index[k] * 4] = 0; }
  const far = thin(m, mesh.grain, color, extra, (v) => lid[v * 3] || lid[v * 3 + 1] || lid[v * 3 + 2], Uint32Array.from(groups.flat()), FAR[+isHat]);
  // ---- движения
  const bones = mesh.bones, clips = [], frames = [];
  const shot = (a) => { const { P, Q } = a.bones(a.p), p = a.p; return { P, Q, s: [p.sq, p.long, max(p.hz * who.kL + p.up, 0)] }; };
  /// `n` кадров; у замкнутых ещё `over` — ими конец переходит в начало.
  const take = (fps, n, over, a, next) => {
    const f = []; for (let k = 0; k < n + over; k++) { f.push(shot(a)); next(); }
    for (let k = 0; k < over; k++) { const t = k / over, x = f[n + k], y = f[k]; f[k] = { P: y.P.map((p, b) => p.map((c, j) => mix(x.P[b][j], c, t))), Q: y.Q.map((q, b) => slerp(x.Q[b], q, t)), s: y.s.map((c, j) => mix(x.s[j], c, t)) }; }
    clips.push([n, fps, over ? 1 : 0]); frames.push(...f.slice(0, n));
  };
  const actor = (o = {}, warm = 3) => { const a = Object.assign(new Actor(who), { wink: 1e9 }, o); for (let t = 0; t < warm; t += 1 / 120) a.tick(1 / 120); return a; };
  const run = (a, dt) => () => { const k = Math.ceil(dt * 120); for (let j = 0; j < k; j++) a.tick(dt / k); };
  const step_ = (a, cycle, n) => { const dt = cycle / n; a.ph = 0; return run(a, dt); };
  if (!isHat) {
    let a = actor(); take(15, 90, 15, a, run(a, 1 / 15));
    a = actor({ base: 'run' }); take(24, 24, 6, a, step_(a, who.pace.run.cycle, 24));
    a = actor({ low: true }); take(15, 60, 15, a, run(a, 1 / 15));
    a = actor({ base: 'walk', low: true }); take(32, 32, 8, a, step_(a, who.pace.sneak.cycle, 32));
    a = actor(); a.play('push'); take(30, 28, 0, a, run(a, 1 / 30));
    a = actor(); a.play('jump'); take(30, 37, 0, a, run(a, 1 / 30));
    a = actor({ armed: true }); take(15, 60, 15, a, run(a, 1 / 15));
  }
  const B = bones.length, wide = B * 7 + 3, anim = new Int16Array(frames.length * wide);
  frames.forEach(({ P, Q, s }, k) => {
    const o = k * wide;
    for (let b = 0; b < B; b++) { const was = k ? frames[k - 1].Q[b] : [0, 0, 0, 1], q = dot4(Q[b], was) < 0 ? Q[b] = Q[b].map((c) => -c) : Q[b]; q.forEach((c, j) => { anim[o + b * 7 + j] = Math.round(c * 32767); }); P[b].forEach((c, j) => { const x = Math.round(c * 1000); if (abs(x) > 32767) throw new Error('кость далеко: ' + bones[b].name); anim[o + b * 7 + 4 + j] = x; }); }
    s.forEach((c, j) => { anim[o + B * 7 + j] = Math.round(c * 1000); });
  });
  function dot4(a, b) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]; }
  // ---- заголовок: слова по четыре байта
  const word = [], int = (...x) => x.forEach((v) => word.push(new Uint8Array(new Int32Array([v]).buffer))), real = (...x) => x.forEach((v) => word.push(new Uint8Array(new Float32Array([v]).buffer)));
  const bent = bentOf(mesh), long = (p) => p.reach / p.stance * (who.kL ?? 1);
  int(n, ...groups.map((g) => g.length), B, clips.length, isHat ? 0 : 7, isHat ? 0 : who.B.head, isHat ? 0 : who.B.gun);
  real(mesh.grain, isHat ? 1 : long(who.pace.run), isHat ? 1 : long(who.pace.sneak));
  bones.forEach((b, k) => { int(b.parent, bent.includes(k) ? 1 : 0); real(...b.at); });
  for (const [k, fps, loop] of clips) { int(k, loop); real(fps); }
  if (!isHat) for (const hat of CAPS.slice(1)) {
    await hat.load();
    const s = who.sit(hat), f = Object.entries(s.folds);
    real(...s.q, ...s.at, ...s.fit, ...(s.room ?? [0, 1, 1, 0])); int(s.ears ? 1 : 0, f.length);
    for (let k = 0; k < 2; k++) { int(f[k] ? +f[k][0] : -1); real(...(f[k]?.[1].q ?? [0, 0, 0, 1]), ...(f[k]?.[1].at ?? [0, 0, 0])); }
  }
  // ---- столбцами и разностями: так числа жмутся втрое лучше
  const parts = [...word], squeeze = (a, w) => {
    const len = a.length / w, size = a.BYTES_PER_ELEMENT, b = new Uint8Array(a.length * size);
    for (let c = 0; c < w; c++) { let was = 0; for (let k = 0; k < len; k++) { const v = a[k * w + c], d = (v - was) | 0; was = v; for (let j = 0; j < size; j++) b[(c * size + j) * len + k] = d >> (8 * j) & 255; } }
    parts.push(b);
  };
  squeeze(m.pos, 4); squeeze(m.nor, 4); squeeze(color, 4); squeeze(extra, 4); squeeze(lid, 3); squeeze(m.bone, 4); squeeze(m.weight, 4); squeeze(far.to, 1); squeeze(Uint32Array.from(groups.flat()), 1); squeeze(anim, wide);
  const all = new Uint8Array(await new Blob(parts).arrayBuffer());
  let s = ''; for (let k = 0; k < all.length; k += 32768) s += String.fromCharCode(...all.subarray(k, k + 32768));
  window.baked = btoa(s);
  return { key: who.key, size: baked.length, full: groups.flat().length / 3, far: far.left };
}

/// Сетка для дали: вершины по одной сливаются с соседними там, где меньше страдают форма, цвет и сгиб, пока не останется `goal`
/// треугольников. Возвращает, во что слилась каждая. `eye` — глаз ли вершина. Работает на странице.
function thin(m, grain, color, extra, eye, index, goal) {
  const n = m.pos.length / 4, to = Uint32Array.from({ length: n }, (_, v) => v), near = Array.from({ length: n }, () => []), alive = new Uint8Array(index.length / 3).fill(1);
  // швы и полюса (дно ведра) — вершины в одном месте: сшиваем, иначе по ним расползутся дыры
  const spots = new Map();
  for (let v = 0; v < n; v++) {
    const key = [0, 1, 2].map((c) => m.pos[v * 4 + c]).join() + ',' + [0, 1, 2, 3].map((c) => m.bone[v * 4 + c]).join(), same = spots.get(key) ?? spots.set(key, []).get(key);
    const mate = same.find((x) => m.nor[x * 4] * m.nor[v * 4] + m.nor[x * 4 + 1] * m.nor[v * 4 + 1] + m.nor[x * 4 + 2] * m.nor[v * 4 + 2] > 0.7 * 127 * 127);
    if (mate === undefined) same.push(v); else to[v] = mate;
  }
  index = index.map((v) => to[v]);
  const P = (v) => [m.pos[v * 4] / grain, m.pos[v * 4 + 1] / grain, m.pos[v * 4 + 2] / grain];
  const normal = (a, b, c) => { const u = b.map((x, k) => x - a[k]), w = c.map((x, k) => x - a[k]); return [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]]; };
  // у вершины: сумма квадратов расстояний до плоскостей вокруг (как у Гарланда и Хекберта) и площадь
  const Q = new Float64Array(n * 10), area = new Float64Array(n), at = (v, p) => {
    const q = Q.subarray(v * 10, v * 10 + 10), [x, y, z] = p;
    return q[0] * x * x + 2 * q[1] * x * y + 2 * q[2] * x * z + 2 * q[3] * x + q[4] * y * y + 2 * q[5] * y * z + 2 * q[6] * y + q[7] * z * z + 2 * q[8] * z + q[9];
  };
  let left = alive.length;
  for (let t = 0; t < alive.length; t++) {
    const v = [index[t * 3], index[t * 3 + 1], index[t * 3 + 2]];
    if (v[0] === v[1] || v[1] === v[2] || v[2] === v[0]) { alive[t] = 0; left--; continue; }
    const a = P(v[0]), c = normal(a, P(v[1]), P(v[2])), l = Math.hypot(...c);
    v.forEach((x) => near[x].push(t));
    if (!l) continue;
    const [x, y, z] = c.map((k) => k / l), d = -(x * a[0] + y * a[1] + z * a[2]), s = l / 6;
    for (const k of v) { area[k] += s; [x * x, x * y, x * z, x * d, y * y, y * z, y * d, z * z, z * d, d * d].forEach((q, j) => { Q[k * 10 + j] += q * s; }); }
  }
  // краска: цвет, свечение, тень в складке, толщина контура; у вершины — сумма и сумма квадратов по всему, что в неё слилось
  const PAINT = 6, tone = new Float32Array(n * PAINT), sum = new Float64Array(n * PAINT), sq = new Float64Array(n);
  for (let v = 0; v < n; v++) {
    const c = [color[v * 4] / 255, color[v * 4 + 1] / 255, color[v * 4 + 2] / 255, extra[v * 4 + 2] / 255, m.pos[v * 4 + 3] / 32767 * 0.7, extra[v * 4] / 255];
    c.forEach((x, k) => { tone[v * PAINT + k] = x; sum[v * PAINT + k] = x * area[v]; sq[v] += x * x * area[v]; });
  }
  const paint = (v, b) => { let e = sq[v]; for (let k = 0; k < PAINT; k++) { const x = tone[b * PAINT + k]; e += area[v] * x * x - 2 * x * sum[v * PAINT + k]; } return Math.max(e, 0); };
  // нормаль и кости
  const unlike = (a, b) => {
    let d = 0, w = 0;
    for (let c = 0; c < 3; c++) d += 0.1 * ((m.nor[a * 4 + c] - m.nor[b * 4 + c]) / 127) ** 2;
    for (let j = 0; j < 4; j++) { w += m.weight[a * 4 + j]; for (let k = 0; k < 4; k++) if (m.bone[a * 4 + j] === m.bone[b * 4 + k] && m.weight[b * 4 + k]) { w -= Math.min(m.weight[a * 4 + j], m.weight[b * 4 + k]); break; } }
    return d + (w / 255) ** 2;
  };
  const around = (v) => { const s = new Map(); for (const t of near[v]) if (alive[t]) for (let k = 0; k < 3; k++) { const x = index[t * 3 + k]; if (x !== v) s.set(x, (s.get(x) ?? 0) + 1); } return s; };
  // зрачок и блик в глазу: где цвет меняется резко, вершины стоят как стояли, иначе взгляд мутнеет
  const stay = to.map((_, v) => eye(v) && [...around(v).keys()].some((x) => [0, 1, 2, 3].some((k) => Math.abs(tone[v * PAINT + k] - tone[x * PAINT + k]) > 0.1)));
  // куча: [цена, кто, в кого, поколения обоих]
  const heap = [], age = new Uint32Array(n);
  const push = (e) => { let i = heap.push(e) - 1; while (i) { const u = (i - 1) >> 1; if (heap[u][0] <= e[0]) break; heap[i] = heap[u]; i = u; } heap[i] = e; };
  const pop = () => { const top = heap[0], e = heap.pop(); if (heap.length) { let i = 0; for (;;) { let c = 2 * i + 1; if (c >= heap.length) break; if (c + 1 < heap.length && heap[c + 1][0] < heap[c][0]) c++; if (heap[c][0] >= e[0]) break; heap[i] = heap[c]; i = c; } heap[i] = e; } return top; };
  const offer = (a, b) => { if (stay[a]) return; const p = P(b); push([at(a, p) + at(b, p) + 0.02 * (area[a] * unlike(a, b) + paint(a, b) + paint(b, b)), a, b, age[a], age[b]]); };
  // длина краёв: дыра её увеличит. Край ещё и держит форму: у него своя плоскость, поперёк поверхности
  const hem = (hold) => {
    let long = 0;
    for (let v = 0; v < n; v++) for (const [x, k] of around(v)) if (k === 1 && v < x) {
      const a = P(v), b = P(x), e = b.map((c, j) => c - a[j]), l = Math.hypot(...e);
      long += l;
      if (!hold || !l) continue;
      const t = near[v].find((q) => alive[q] && [0, 1, 2].some((j) => index[q * 3 + j] === x)), f = normal(...[0, 1, 2].map((j) => P(index[t * 3 + j]))), w = normal([0, 0, 0], e, f), s = Math.hypot(...w);
      if (!s) continue;
      const [i, j, o] = w.map((c) => c / s), d = -(i * a[0] + j * a[1] + o * a[2]);
      for (const k of [v, x]) [i * i, i * j, i * o, i * d, j * j, j * o, j * d, o * o, o * d, d * d].forEach((q, u) => { Q[k * 10 + u] += q * l * l; });
    }
    return long;
  };
  const edge = hem(true);
  for (let v = 0; v < n; v++) for (const x of around(v).keys()) offer(v, x);
  while (left > goal && heap.length) {
    const [, a, b, x, y] = pop();
    if (x !== age[a] || y !== age[b] || to[a] !== a || to[b] !== b) continue;
    const A = around(a), B = around(b), rim = (s) => [...s.values()].includes(1), common = [...A.keys()].filter((v) => B.has(v)).length;
    // край держится края, поверхность не слипается и не выворачивается
    if (!A.has(b) || common !== A.get(b) || (rim(A) && A.get(b) !== 1)) continue;
    const p = P(b), turned = near[a].some((t) => { if (!alive[t]) return false; const v = [index[t * 3], index[t * 3 + 1], index[t * 3 + 2]]; if (v.includes(b)) return false; const o = normal(...v.map(P)), w = normal(...v.map((k) => (k === a ? p : P(k)))); return o[0] * w[0] + o[1] * w[1] + o[2] * w[2] < 0.3 * Math.hypot(...o) * Math.hypot(...w); });
    if (turned) continue;
    for (const t of near[a]) if (alive[t]) { const k = t * 3; if (index[k] === b || index[k + 1] === b || index[k + 2] === b) { alive[t] = 0; left--; } else { for (let j = 0; j < 3; j++) if (index[k + j] === a) index[k + j] = b; near[b].push(t); } }
    near[b] = near[b].filter((t) => alive[t]); near[a] = [];
    for (let j = 0; j < 10; j++) Q[b * 10 + j] += Q[a * 10 + j];
    for (let j = 0; j < PAINT; j++) sum[b * PAINT + j] += sum[a * PAINT + j];
    sq[b] += sq[a]; area[b] += area[a]; to[a] = b; age[b]++;
    for (const v of around(b).keys()) { offer(b, v); offer(v, b); }
  }
  const torn = hem(false);
  if (torn > edge * 1.02 + 0.5) throw new Error(`издали дыра: края было ${edge.toFixed(1)}, стало ${torn.toFixed(1)}`);
  for (let v = 0; v < n; v++) { let k = v; while (to[k] !== k) k = to[k]; to[v] = k; }
  return { to, left };
}

/// PNG без прозрачности: холст браузера портит цвет прозрачных точек.
function png(data) {
  const w = 1024, h = Math.ceil(data.length / 3 / w), raw = Buffer.alloc(h * (w * 3 + 1));
  for (let y = 0; y < h; y++) data.copy(raw, y * (w * 3 + 1) + 1, y * w * 3, Math.min((y + 1) * w * 3, data.length));
  const chunk = (type, body) => { const b = Buffer.concat([Buffer.from(type), body]), o = Buffer.alloc(b.length + 8); o.writeUInt32BE(body.length); b.copy(o, 4); o.writeUInt32BE(zlib.crc32(b), b.length + 4); return o; };
  const head = Buffer.alloc(13); head.writeUInt32BE(w); head.writeUInt32BE(h, 4); head.set([8, 2, 0, 0, 0], 8);
  return Buffer.concat([Buffer.from('\x89PNG\r\n\x1a\n', 'latin1'), chunk('IHDR', head), chunk('IDAT', zlib.deflateSync(raw, { level: 9, memLevel: 9 })), chunk('IEND', Buffer.alloc(0))]);
}

const page = path.join(dir, 'bake.html');
fs.writeFileSync(page, fs.readFileSync(path.join(dir, 'all.html'), 'utf8').replace('delete this.mesh.data;', 'this.mesh.raw = m; delete this.mesh.data;'));
const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'cast-'));
const chrome = spawn(CHROME, ['--headless=new', '--mute-audio', '--remote-debugging-port=0', `--user-data-dir=${temp}`, '--no-first-run', '--use-angle=metal', 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
const link = await new Promise((ok) => { let b = ''; chrome.stderr.on('data', (d) => { b += d; const m = b.match(/ws:\/\/\S+/); if (m) ok(m[0]); }); });
const tab = (await (await fetch(`http://127.0.0.1:${new URL(link).port}/json`)).json()).find((t) => t.type === 'page'), ws = new WebSocket(tab.webSocketDebuggerUrl);
await new Promise((r) => { ws.onopen = r; });
ws.onclose = () => { chrome.kill(); if (!done) { console.error('связь с браузером оборвалась'); process.exit(1); } };
let id = 0, done = false; const wait = new Map();
ws.onmessage = (m) => { const d = JSON.parse(m.data); wait.get(d.id)?.(d.result); wait.delete(d.id); };
const send = (method, params = {}) => new Promise((r) => { wait.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
const js = async (expression) => { const r = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true }); if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text); return r.result.value; };
try {
  await send('Page.enable');
  await send('Page.navigate', { url: 'file://' + page });
  for (let k = 0; k < 100 && !(await js('typeof ready !== "undefined"')); k++) await new Promise((r) => setTimeout(r, 100));
  await js('ready.then(() => { window.requestAnimationFrame = () => 0; })');
  await js(`window.FAR = ${JSON.stringify(FAR)}; window.thin = ${thin}; window.bake = ${bake}`);
  fs.mkdirSync(out, { recursive: true });
  const [people, hats] = await js('[RIGS.length, WARDROBE.length]');
  for (let k = 0; k < people + hats; k++) {
    const r = await js(`bake(${k < people ? k : k - people}, ${k >= people})`);
    // кусками: сообщение больше четырёх мегабайт сокет Node не принимает и рвёт связь
    let data = ''; while (data.length < r.size) data += await js(`baked.substr(${data.length}, 1e6)`);
    const file = png(Buffer.from(data, 'base64'));
    fs.writeFileSync(path.join(out, r.key + '.png'), file);
    console.log(r.key.padEnd(8), Math.round(r.size * 0.75 / 1024), '→', Math.round(file.length / 1024), 'КБ, издали', r.far, 'треугольников из', r.full);
  }
} finally {
  done = true; ws.close(); chrome.kill();
  setTimeout(() => { fs.rmSync(temp, { recursive: true, force: true }); }, 300);
}
