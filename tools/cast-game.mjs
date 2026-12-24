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
  squeeze(m.pos, 4); squeeze(m.nor, 4); squeeze(color, 4); squeeze(extra, 4); squeeze(lid, 3); squeeze(m.bone, 4); squeeze(m.weight, 4); squeeze(Uint32Array.from(groups.flat()), 1); squeeze(anim, wide);
  const all = new Uint8Array(await new Blob(parts).arrayBuffer());
  let s = ''; for (let k = 0; k < all.length; k += 32768) s += String.fromCharCode(...all.subarray(k, k + 32768));
  window.baked = btoa(s);
  return { key: who.key, size: baked.length };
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
  await js('window.bake = ' + bake);
  fs.mkdirSync(out, { recursive: true });
  const [people, hats] = await js('[RIGS.length, WARDROBE.length]');
  for (let k = 0; k < people + hats; k++) {
    const r = await js(`bake(${k < people ? k : k - people}, ${k >= people})`);
    // кусками: сообщение больше четырёх мегабайт сокет Node не принимает и рвёт связь
    let data = ''; while (data.length < r.size) data += await js(`baked.substr(${data.length}, 1e6)`);
    const file = png(Buffer.from(data, 'base64'));
    fs.writeFileSync(path.join(out, r.key + '.png'), file);
    console.log(r.key.padEnd(8), Math.round(r.size * 0.75 / 1024), '→', Math.round(file.length / 1024), 'КБ');
  }
} finally {
  done = true; ws.close(); chrome.kill();
  setTimeout(() => { fs.rmSync(temp, { recursive: true, force: true }); }, 300);
}
