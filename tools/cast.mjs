// Чушпаны в объёме: лепит каждого из tools/cast/<ключ>.mjs и собирает страницу docs/CAST.html.
//   node tools/cast.mjs enot              — слепить енота, страница с ним одним: target/cast/enot.html
//   node tools/cast.mjs enot голова,усы   — перелепить только эти части, остальные прежние
//   node tools/cast.mjs enot page         — только краска, повадки и страница: лепка прежняя (секунда)
//   DRAFT=1 node tools/cast.mjs enot      — начерно, крупной сеткой, раза в четыре быстрее
//   node tools/cast.mjs vos               — слепить шапку (tools/cast/hats), страница со всеми чушпанами в ней: target/cast/vos.html
//   node tools/cast.mjs all               — слепить тех, кого ещё нет в target/cast, и собрать docs/CAST.html со всеми
//   GAME=1 node tools/cast.mjs all        — то же для игры, сеткой покрупнее: target/cast/game; дальше — tools/cast-game.mjs
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import zlib from 'node:zlib';
import { fileURLToPath } from 'node:url';
import { Worker, isMainThread, parentPort, workerData } from 'node:worker_threads';
import { SEATS } from './cast/hats/seats.mjs';
import { add, sub, dot, cross, norm, clamp, abs, min, max, hypot, flip, none, skin, MAT } from './cast/kit.mjs';

/// Порядок — как в `CHARACTERS` игры.
const ORDER = ['enot', 'golub', 'krysa', 'vorona', 'zhaba', 'opossum', 'chayka', 'mysh', 'lisa', 'blokha', 'mol', 'krot'];
/// Порядок — как в `HATS` игры, без «Без шапки».
const HATS = ['ush', 'vos', 'cap', 'bucket', 'crown', 'pom', 'paper'];
const source = (key) => `./cast/${HATS.includes(key) ? 'hats/' : ''}${key}.mjs`;
const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..'), GAME = !!process.env.GAME, cache = path.join(root, 'target/cast', GAME ? 'game' : '');
const load = async (key) => (await import(source(key))).default;
/// Точек координаты на единицу мира: дальше 23 от нуля лепить нельзя.
const GRAIN = 1400, ROUGH = process.env.DRAFT || GAME ? 1.7 : 1;
const KIND = { pos: Int16Array, nor: Int8Array, flow: Int8Array, aux: Int16Array, bone: Uint8Array, weight: Uint8Array, index: Uint32Array };

const inside = (p, lo, hi) => p.every((c, i) => c > lo[i] && c < hi[i]);
/// Насколько открыто место: рядом ли другие части (в покое).
const open = (p, n, list) => {
  let dark = 0;
  for (const [h, k] of [[0.3, 0.9], [0.8, 0.5], [1.6, 0.28], [2.8, 0.16]]) {
    const q = add(p, n, h);
    let d = h;
    for (const o of list) for (const w of o.twin ? [q, flip(q)] : [q]) if (inside(w, o.lo, o.hi)) d = min(d, o.sdf(...w));
    dark += k * (h - max(d, 0)) / h;
  }
  return clamp(1 - dark);
};
const s8 = (x) => Math.round(clamp(x, -1, 1) * 127);
/// Часть целиком: точки со всем, что нужно шейдеру, и треугольники.
function sculpt({ rig, parts }, part) {
  const out = Object.fromEntries(Object.keys(KIND).map((k) => [k, []])), { legs, tall, id } = rig;
  // для игры: у шапок детали тоньше, а зрачок рисуют сами вершины
  // `game` у части — своя густота: краска живёт в вершинах, и узор мельче сетки расплывается
  const coarse = GAME ? part.game ?? (part.mat === MAT.EYE ? 0.6 : rig.at ? ROUGH : 1.25) : ROUGH;
  const near = parts.filter((p) => !p.gun === !part.gun && !p.mesh && !p.tiny);
  const { pos, nor, index } = part.mesh ? part.mesh() : skin(part.sdf, part.lo, part.hi, part.cell * coarse), sdf = part.sdf ?? (() => 1);
  for (const m of part.twin ? [1, -1] : [1]) {
    const base = out.pos.length / 4;
    pos.forEach((p, i) => {
      const n = nor[i], u = norm(cross(n, abs(n[2]) < 0.8 ? [0, 0, 1] : [1, 0, 0])), w = cross(n, u), e = 0.2;
      // вмятина (меньше нуля) или гребень: туда ляжет тушь или свет
      const dent = [u, w, u.map((c) => -c), w.map((c) => -c)].reduce((a, t) => a + sdf(...add(p, t, e)), 0) / 4 / e;
      const f = (part.flow || (() => [0, 0, 1]))(p), flat = norm(sub(f, n.map((c) => c * dot(f, n))));
      const bones = part.bones(p).filter((b) => b[1] > 0.004).sort((a, b) => b[1] - a[1]).slice(0, 4), sum = bones.reduce((a, b) => a + b[1], 0);
      while (bones.length < 4) bones.push([bones[0][0], 0]);
      const wt = bones.map((b) => Math.round(b[1] / sum * 255));
      wt[0] += 255 - wt.reduce((a, b) => a + b);
      const t = part.gun ? p : tall(p), k = !part.gun && p[2] > legs.low && p[2] < legs.high ? 1 + legs.lift / (legs.high - legs.low) : 1;
      out.pos.push(...[t[0] * m, t[1], t[2]].map((c) => Math.round(c * GRAIN)), Math.round(open(p, n, near) * 32767));
      const nn = k > 1 ? norm([n[0], n[1], n[2] / k]) : n;
      out.nor.push(s8(nn[0] * m), s8(nn[1]), s8(nn[2]), part.mat);
      out.flow.push(s8(flat[0] * m), s8(flat[1]), s8(flat[2]), s8(dent * 2));
      out.aux.push(...(part.aux || none)(p).slice(0, 2).map((c) => Math.round(clamp(c, -10, 10) * 3000)));
      out.bone.push(...bones.map((b) => id(m < 0 ? b[0].replace(/R$/, 'L') : b[0])));
      out.weight.push(...wt);
    });
    for (let i = 0; i < index.length; i += 3) out.index.push(base + index[i], base + index[i + (m > 0 ? 1 : 2)], base + index[i + (m > 0 ? 2 : 1)]);
  }
  // самопроверка: числа целы, поверхность смотрит наружу
  let vol = 0;
  for (let i = 0; i < out.index.length; i += 3) { const [a, b, c] = [0, 1, 2].map((k) => { const v = out.index[i + k] * 4; return [out.pos[v], out.pos[v + 1], out.pos[v + 2]]; }); vol += dot(a, cross(b, c)); }
  if (!(vol > 0) || out.pos.some((c) => !Number.isFinite(c) || abs(c) > 32767)) throw new Error('часть слеплена криво (пусто, вывернута или дальше 23 от нуля): ' + part.name);
  return Object.fromEntries(Object.entries(KIND).map(([k, T]) => [k, Buffer.from(new T(out[k]).buffer).toString('base64')]));
}

if (!isMainThread) {
  const who = await load(workerData);
  parentPort.on('message', (i) => parentPort.postMessage({ i, part: sculpt(who, who.parts[i]) }));
  parentPort.postMessage({});
} else {
  const [key = 'all', what] = process.argv.slice(2);
  fs.mkdirSync(cache, { recursive: true });
  const keys = key === 'all' ? [...ORDER, ...HATS].filter((k) => fs.existsSync(path.join(root, 'tools', source(k)))) : [key], made = new Map();
  for (const k of keys) {
    const who = await load(k), file = path.join(cache, k + '.json');
    const old = fs.existsSync(file) ? JSON.parse(fs.readFileSync(file)) : {};
    const need = key === 'all' || what === 'page' ? who.parts.filter((p) => !old[p.name]) : what ? who.parts.filter((p) => what.split(',').includes(p.name)) : who.parts;
    if (what && what !== 'page' && !need.length) throw new Error('нет такой части; есть: ' + who.parts.map((p) => p.name).join(', '));
    const parts = need.length ? { ...old, ...await model(k, who, need) } : old;
    if (need.length) fs.writeFileSync(file, JSON.stringify(parts));
    made.set(k, pack(who, parts));
  }
  // остальное — из уже слепленного: шапке нужны все головы, чушпану — все шапки
  for (const k of key === 'all' ? [] : HATS.includes(key) ? ORDER : HATS) {
    const file = path.join(cache, k + '.json'), who = fs.existsSync(file) && await load(k), parts = who && JSON.parse(fs.readFileSync(file));
    if (who && who.parts.every((p) => parts[p.name])) made.set(k, pack(who, parts));
  }
  const list = (order) => order.filter((k) => made.has(k)).map((k) => made.get(k)).join(',\n');
  const page = fs.readFileSync(path.join(root, 'tools/cast/page.html'), 'utf8')
    .replace('/*FONT*/', () => fs.readFileSync(path.join(root, 'assets/fonts/RussoOne.woff2')).toString('base64'))
    .replace('/*CAST*/', () => list(ORDER))
    .replace('/*HATS*/', () => list(HATS));
  const file = key === 'all' && !GAME ? path.join(root, 'docs/CAST.html') : path.join(cache, key + '.html');
  fs.writeFileSync(file, page);
  console.log(path.relative(root, file), Math.round(page.length / 1024), 'КБ');
}

/// Слепить части в несколько потоков, крупные вперёд.
function model(key, who, need) {
  const size = (p) => (p.mesh ? 0 : p.hi.reduce((a, c, i) => a * (c - p.lo[i]) / p.cell, 1)), queue = [...need].sort((a, b) => size(b) - size(a)), done = {};
  return Promise.all(Array.from({ length: min(need.length, max(os.cpus().length - 4, 2)) }, () => new Promise((ok, no) => {
    const w = new Worker(new URL(import.meta.url), { workerData: key });
    w.on('error', no).on('message', ({ i, part }) => {
      if (part) { done[who.parts[i].name] = part; console.log(who.parts[i].name.padEnd(16), String(part.index.length / 16).padStart(7), 'треугольников'); }
      const next = queue.shift();
      if (next) w.postMessage(who.parts.indexOf(next)); else { w.terminate(); ok(); }
    });
  }))).then(() => done);
}

/// Числа по столбцам и разностями — так они жмутся втрое лучше. Обратное — `unpack` в page.html.
function squeeze(all) {
  const out = [];
  for (const [k, T] of Object.entries(KIND)) {
    const a = all[k], n = { pos: 4, nor: 4, flow: 4, aux: 2, bone: 4, weight: 4, index: 1 }[k], w = T.BYTES_PER_ELEMENT, len = a.length / n, buf = Buffer.alloc(a.length * w);
    for (let c = 0; c < n; c++) { let was = 0; for (let i = 0; i < len; i++) { const v = a[i * n + c], d = (v - was) | 0; was = v; for (let b = 0; b < w; b++) buf[((c * w + b) * len) + i] = d >> (8 * b) & 255; } }
    out.push(buf);
  }
  return zlib.gzipSync(Buffer.concat(out), { level: 9 }).toString('base64');
}
/// Один чушпан строкой JavaScript: скелет, сетка, краска, повадки.
function pack(who, parts) {
  const { rig } = who, all = Object.fromEntries(Object.keys(KIND).map((k) => [k, []])), draws = [];
  for (const part of who.parts) {
    const base = all.pos.length / 4, first = all.index.length;
    for (const [k, T] of Object.entries(KIND)) { const b = Buffer.from(parts[part.name][k], 'base64'), a = new T(b.buffer.slice(b.byteOffset, b.byteOffset + b.length)); for (const x of a) all[k].push(k === 'index' ? x + base : x); }
    draws.push({ first, count: all.index.length - first, head: !!part.head, gun: !!part.gun, ink: part.ink ?? ![MAT.EYE, MAT.TEETH].includes(part.mat), thin: !!part.thin, bare: SEATS[who.key]?.hide?.includes(part.name) });
  }
  console.log(who.name + ':', all.index.length / 3, 'треугольников,', all.pos.length / 4, 'вершин,', rig.bones.length, 'костей');
  const { at, hand } = rig, len = (...p) => hypot(...sub(rig.tall(p[0]), rig.tall(p[1])));
  const mesh = { bones: rig.bones, draws, grain: GRAIN, legs: rig.legs, count: [all.pos.length / 4, all.index.length], data: squeeze(all) };
  if (hand) Object.assign(mesh, {
    knee: rig.knee, neck: at.head, seat: SEATS[who.key],
    hand: { F: hand.F, N: hand.N, S: hand.S, size: hand.size }, ball: sub(at.ball, at.ankle), heel: sub(rig.heel, at.ankle),
    leg: len(at.hip, at.knee) + len(at.knee, at.ankle), arm: len(at.shoulder, at.elbow) + len(at.elbow, at.wrist),
    dangles: rig.dangles.length,
  });
  const source = (o) => '{' + Object.entries(o).map(([k, v]) => { const s = typeof v === 'function' ? v.toString() : v && typeof v === 'object' && !Array.isArray(v) ? source(v) : JSON.stringify(v); return typeof v === 'function' && new RegExp(`^(async )?\\*?${k}\\s*\\(`).test(s) ? s : `${k}:${s}`; }).join(',\n') + '}';
  return `{key:${JSON.stringify(who.key)},name:${JSON.stringify(who.name)},alt:${JSON.stringify(who.alt)},mesh:${JSON.stringify(mesh)},glsl:${JSON.stringify(who.glsl)},page:${source(who.page || {})}}`;
}
