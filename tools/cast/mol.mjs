// Пушок — моль из бабушкиного шкафа: шар пуха, чёрные глаза с луной внутри, перистые усы и четыре крыла плащом. Не ходит, а порхает.
import { min, max, abs, sqrt, hypot, sin, cos, atan2, PI, clamp, mix, step, add, sub, dot, cross, norm, melt, carve, armpit, egg, cone, tuft, tufts, SPIKE, flip, side, only, bend, chain, along, curve, hairs, skeleton, paws, feet, PISTOL, MAT } from './kit.mjs';

// ---------------------------------------------------------------- суставы

const HEAD = [0, 0.1, 9.7];
const SHOULDER = [2.1, 0.1, 8.5], ELBOW = [3.8, -0.4, 6.8], WRIST = [5.0, 0.55, 5.2];
const HIP = [1.25, 0, 4.9], KNEE = [1.9, 0.5, 3.0], ANKLE = [1.85, -0.25, 0.9], BALL = [1.85, 1.0, 0.36];
const HAND = paws({ elbow: ELBOW, wrist: WRIST, size: 0.86, wide: 1.05 }), { F } = HAND;
const FEET = feet({ ankle: ANKLE, ball: BALL, size: 0.8, toes: [[-0.95, 2.2, 0.36], [0, 2.75, 0.38], [0.95, 2.1, 0.36]], r: [0.42, 0.95, 0.4] });
/// Ус: дуга вверх и в сторону.
const ANT = [[1.0, 1.5, 15.0], [2.1, 1.75, 18.0], [4.4, 1.5, 20.0], [7.3, 1.0, 19.6], [9.2, 0.6, 18.0]];

/// Крыло — лист вдоль `d`, передний край к `s`. `lead`, `trail` — ширина вперёд и назад.
const wingOf = (o, d, L, lead, trail) => { d = norm(d); const u = [-d[2], 0, d[0]], s = norm(sub(u, d.map((c) => c * dot(u, d)))); return { o, d, s, n: cross(d, s), L, lead, trail }; };
const FORE = wingOf([1.0, -1.75, 9.4], [0.8, -0.1, -0.6], 9.8, 1.25, 3.3), HIND = wingOf([0.9, -1.4, 8.3], [0.58, -0.1, -0.81], 7.8, 1.9, 2.1);
const mid = (w) => add(w.o, w.d, w.L * 0.48);
const rig = skeleton({
  at: { hips: [0, 0, 5.0], spine: [0, 0, 6.0], chest: [0, 0, 7.3], neck: [0, -0.1, 9.0], head: HEAD, ear: ANT[0], shoulder: SHOULDER, elbow: ELBOW, wrist: WRIST, hip: HIP, knee: KNEE, ankle: ANKLE, ball: BALL },
  hand: HAND, heel: [1.85, -1.3, 0],
  extra: ['R', 'L'].flatMap((s) => [['fa', 'chest', FORE.o], ['fb', 'fa' + s, mid(FORE)], ['ha', 'chest', HIND.o], ['hb', 'ha' + s, mid(HIND)], ['an', 'ear' + s, curve(ANT, 1.6)]].map(([n, parent, p]) => ({ name: n + s, parent, at: s === 'R' ? p : flip(p) }))),
});

// ---------------------------------------------------------------- пух

const rnd = (i) => { const s = sin(i * 127.1 + 11.7) * 43758.5453; return s - Math.floor(s); };
const SOFT = [0.75, 1, 0.76, 0.38, 0];
/// Прядь пуха: широкая, корень утоплен в шубу, кончик приподнят; длинная расходится на три острия. `o` — наружу, `v` — куда лежит.
const lock = (p, o, v, l, r, i, up = 0.34) => {
  const u = norm(cross(v, o)), one = (k, l, r, n) => tuft(add(add(p, o, -0.5 * r), u, k * 0.5), add(add(add(p, v, l * 0.5), o, 0.16 * l - 0.12 * r), u, k), add(add(add(p, v, l), o, up * l), u, k * (1.5 + n)), r, 0.02, SOFT);
  const main = one((rnd(i) - 0.5) * 0.3 * r, l, r, 0);
  return l < 1.4 ? [main] : [main, one(0.8 * r, l * (0.68 + 0.2 * rnd(i + 5)), r * 0.66, rnd(i + 2) * 0.6), one(-0.8 * r, l * (0.62 + 0.24 * rnd(i + 9)), r * 0.62, rnd(i + 3) * 0.6)];
};
/// Пряди по яйцу `c`, `r`: `len(u)` — длина в этом месте единичного шара (0 — гладко), `aim(o, u)` — куда лежит.
const fluff = (n, c, r, len, aim, wide = 0.4, seed = 0, base = null) => {
  const out = [];
  for (let i = 0; i < n; i++) {
    const z = 1 - 2 * (i + 0.5) / n, a = i * 2.39996 + seed, s = sqrt(1 - z * z), u = [cos(a) * s, sin(a) * s, z], l = len(u) * (0.85 + 0.35 * rnd(i + seed));
    if (l < 0.2) continue;
    const o = norm(u.map((k, j) => k / r[j])), a0 = aim(o, u), v = norm(add(a0, o, -min(dot(a0, o), 0)).map((c, j) => c + 0.3 * (rnd(i * 7 + j + seed) - 0.5)));
    let p = u.map((k, j) => c[j] + k * r[j]);
    for (let k = 0; base && k < 5; k++) p = add(p, o, -base(...p));
    out.push(...lock(p, o, v, l, wide * l ** 0.7, i + seed, base && u[1] > 0 && u[2] > 0 ? 0.2 : 0.34));
  }
  return out;
};
const EYE = [2.2, 2.2, 12.7], EYE_R = [1.8, 1.55, 2.3], LEAN = 0.5, YAW = 0.42;
/// Место в осях глаза: вбок, вперёд, вверх; глаз развёрнут к виску, верх наклонён наружу.
const inEye = (a, y, z) => { a -= EYE[0]; y -= EYE[1]; z -= EYE[2]; const x = a * cos(YAW) - y * sin(YAW); return [x * cos(LEAN) - z * sin(LEAN), a * sin(YAW) + y * cos(YAW), x * sin(LEAN) + z * cos(LEAN)]; };
const eye = (a, y, z, k = 0) => egg(...inEye(a, y, z), 0, 0, 0, ...EYE_R.map((r) => r + k));
const BALL_ = [[0, 0.2, 12.4], [4.05, 3.6, 3.35]];
const nearEye = (u) => { const p = u.map((k, j) => BALL_[0][j] + k * BALL_[1][j]); return hypot(...inEye(abs(p[0]), p[1], p[2]).map((k, j) => k / EYE_R[j] * (j === 1 ? 0.6 : 1))); };
/// Лежит от лица назад, на затылке — вниз; у глаз и рта пряди короткие, лицо вырастает из пуха.
const away = (o, u) => { const f = [0, 0.96, -0.28], v = norm(sub(u.map((c) => c * dot(u, f)), f)), k = step(0.1, -0.75, u[1]); return norm([mix(v[0], o[0] * 0.5, k), mix(v[1] + 0.35, -0.35, k), mix(v[2] - 0.12, -0.95, k)]); };
const furLen = (u) => {
  if (u[1] < 0) return 3.1;
  const e = nearEye(u);
  return e < 1.1 || abs(u[0]) < 0.36 && u[2] > -0.74 && u[2] < 0.52 ? 0 : mix(mix(1.0, 2.4, step(1.1, 2.0, e)), 3.1, step(0.35, 0, u[1]));
};
/// Пелерина: три ряда широких прядей от горла по плечам, спереди пышнее.
const RUFF = [];
for (const [j, n, r0, z0, r1, z1, w] of [[0, 17, 1.9, 7.9, 3.5, 5.0, 0.7], [1, 18, 2.0, 8.9, 4.1, 6.0, 0.74], [2, 15, 1.7, 9.7, 4.3, 7.3, 0.7], [3, 13, 1.3, 10.3, 3.9, 8.7, 0.6], [4, 11, 0.5, 10.5, 2.7, 9.8, 0.5]]) for (let i = 0; i < n; i++) {
  const t = (i + j * 0.5 + 0.35 * rnd(i + j * 20)) / n * 2 * PI, k = 0.5 + 0.5 * cos(t), s = 0.9 + 0.2 * rnd(i * 2 + j * 7), at = (r, h) => [sin(t) * r * 1.02, cos(t) * r * 0.9 + 0.1, h], a = at(r0, z0), c = at(mix(0.86, 1, k) * r1 * s, z1 - 0.45 * k + 0.4 * (rnd(i * 3 + j) - 0.5)), o = [sin(t) * 0.8, cos(t) * 0.8, 0.6], v = sub(c, a), l = hypot(...v);
  RUFF.push(...lock(a, o, v.map((q) => q / l), l, w * (0.9 + 0.2 * rnd(i + j)), i + j * 31, 0.08 + 0.14 * rnd(i * 5 + j)));
}
/// Кусты вдоль руки и ноги.
const along_ = (a, b, rows, n, r, len, seed) => { const d = norm(sub(b, a)), u = norm(cross(d, [0.2, 1, 0.1])), v = cross(d, u), out = []; for (let i = 0; i < rows; i++) for (let k = 0; k < n; k++) { const t = (k + i * 0.5 + 0.4 * rnd(i * 9 + k + seed)) / n * 2 * PI, o = add(u.map((c) => c * cos(t)), v, sin(t)), l = len * (0.85 + 0.3 * rnd(i * 5 + k * 3 + seed)); out.push(...lock(add(add(a, sub(b, a), (i + 0.2) / rows), o, r), o, d, l, 0.34 * r + 0.16, i * 9 + k + seed, 0.24)); } return out; };
const pair = (list) => list.flatMap((t) => [t, { ...t, p: t.p.map(flip), mid: flip(t.mid) }]);
const ARMFUR = pair([...along_(SHOULDER, ELBOW, 2, 6, 0.8, 2.0, 1), ...along_(ELBOW, WRIST, 2, 6, 0.66, 1.4, 40)]), LEGFUR = [...along_([1.45, 0, 4.9], [1.9, 0.45, 2.9], 3, 7, 1.2, 1.9, 80), ...fluff(34, [1.4, 0, 4.8], [1.4, 1.4, 1.4], (u) => (u[0] < -0.4 || u[2] < 0 ? 0 : 1.7), (o) => [o[0] * 0.5, o[1] * 0.5, -0.95], 0.36, 9)].filter((t) => t.p[4][0] > 0.3);
const BELLY = fluff(60, [0, 0, 6.0], [2.35, 2.05, 2.2], (u) => (u[2] > 0.7 ? 0 : mix(1.0, 2.2, step(-0.55, 0, u[2]))), (o) => [o[0] * 0.45, o[1] * 0.45, -0.95], 0.34, 5);

// ---------------------------------------------------------------- голова

const face = (x, y, z) => {
  const a = abs(x);
  let d = egg(x, y, z, ...BALL_[0], ...BALL_[1]);
  d = melt(d, egg(a, y, z, 1.7, 1.5, 11.0, 2.0, 2.0, 1.6), 0.9);
  d = melt(d, egg(x, y, z, 0, 3.35, 11.1, 1.15, 0.95, 0.95), 0.7);
  d = melt(d, eye(a, y, z, 0.14), 0.5);
  return d;
};
const HEADFUR = fluff(190, ...BALL_, furLen, away, 0.31, 0, face);
const head = (x, y, z) => {
  const a = abs(x);
  let d = tufts(x, y, z, HEADFUR, face(x, y, z), 0.2);
  // веки: шар глаза выглядывает из пуха
  const [u, v, w] = inEye(a, y, z);
  d = carve(d, max((hypot(u / EYE_R[0], w / EYE_R[2]) - 0.9) * 1.7, -v - 0.1), 0.12);
  // ротик: ямка полумесяцем
  if (y > 2 && abs(x) < 1.3) d = carve(d, max(grin(x, z), 3.6 - y), 0.08);
  return melt(d, cone(x, y, z, [0, 0, 8.8], [0, 0.1, 10.8], 1.5, 1.9), 0.6);
};
/// Рот: сверху почти прямая черта, снизу дуга; меньше нуля — внутри.
const grin = (x, z) => max(z - 11.0 - 0.32 * x * x, 10.98 - 0.86 * (1 - (x / 0.72) ** 2) - z, abs(x) - 0.72) * 0.8;
const eyes = (x, y, z) => eye(abs(x), y, z);

// ---------------------------------------------------------------- усы

const BARBS = [];
for (let i = 0; i < 25; i++) {
  const t = 0.62 + i / 24 * 3.3, c = curve(ANT, t), d = norm(sub(curve(ANT, t + 0.05), curve(ANT, t - 0.05))), u = norm(cross(d, [0.1, 1, 0])), k = i / 24, l = 1.75 * sin(PI * clamp(k * 0.9 + 0.1)) ** 0.7 + 0.15;
  for (const m of [1, -1]) { const b = [c, add(add(c, u, m * l * 0.55), d, l * 0.3), add(add(add(c, u, m * l * 0.92), d, l * 0.85), [0, 0.18, -0.1])]; BARBS.push(b, b.map(flip)); }
}
const STEM = Array.from({ length: 19 }, (_, i) => curve(ANT, i / 18 * 4));
const stem = (x, y, z) => { let d = 1e9; for (let i = 0; i < 18; i++) d = min(d, cone(x, y, z, STEM[i], STEM[i + 1], 0.2 - i * 0.008, 0.192 - i * 0.008)); return d; };
const antW = (p) => { const q = [abs(p[0]), p[1], p[2]], s = side(p), t = along(q, STEM)[1] / 18 * 4, k = step(1.0, 2.2, t), h = step(0.5, 0.1, t); return [['head', h], ['ear' + s, (1 - h) * (1 - k)], ['an' + s, (1 - h) * k]]; };

// ---------------------------------------------------------------- тело

const trunk = (x, y, z) => {
  let d = egg(x, y, z, 0, 0, 8.2, 2.5, 2.1, 1.9);
  return melt(d, egg(x, y, z, 0, 0, 6.0, 2.35, 2.05, 2.15), 0.9);
};
const arm = (a, y, z) => melt(cone(a, y, z, SHOULDER, ELBOW, 0.9, 0.7), cone(a, y, z, ELBOW, WRIST, 0.7, 0.58), 0.3);
/// Штанина — отдельная часть, шаром внутри живота: в рывке нога уходит назад и шуба на бедре не рвётся.
const leg = (a, y, z) => max(tufts(a, y, z, LEGFUR, melt(cone(a, y, z, [1.4, 0, 4.7], [1.9, 0.45, 3.0], 1.45, 1.05), cone(a, y, z, KNEE, [ANKLE[0], ANKLE[1], 1.0], 0.56, 0.46), 0.35), 0.18), 0.85 - z);
const PIT = armpit({ trunk, arm, shoulder: SHOULDER, elbow: ELBOW, wide: 0.6, from: [-0.9, 0.7] });
const body = (x, y, z) => PIT.slit(tufts(x, y, z, ARMFUR, tufts(x, y, z, BELLY, melt(trunk(x, y, z), arm(abs(x), y, z), 0.5), 0.2), 0.18), x, y, z);

const cape = (x, y, z) => tufts(x, y, z, RUFF, egg(x, y, z, 0, 0.1, 8.5, 2.25, 2.0, 1.85), 0.2);

// ---------------------------------------------------------------- крылья

const inWing = (w, p) => { const r = sub(p, w.o); return [dot(r, w.d), dot(r, w.s), dot(r, w.n)]; };
/// Полуширина листа на доле `t`: у переднего края горб ближе к корню, у заднего — к концу; кромка в мелкий фестон.
const oval = (t) => sqrt(max(1 - (2 * t - 1) ** 2, 0));
const lead = (w, t) => w.lead * oval(clamp(t) ** 0.8), trail = (w, t) => w.trail * oval(clamp(t) ** 1.45) + 0.1 * cos(t * w.L * 7) * step(0.3, 0.5, t) * step(1, 0.92, t);
const sheet = (w) => (x, y, z) => {
  const [h, s, n] = inWing(w, [x, y, z]), t = h / w.L, f = s > 0 ? lead : trail, e = 0.02, W = f(w, t), g = (f(w, t + e) - f(w, t - e)) / (2 * e * w.L);
  const d = h < 0 ? hypot(h, s) : h > w.L ? hypot(h - w.L, s) : (abs(s) - W) / hypot(1, g);
  const bow = 0.007 * h * h + 0.05 * cos(s * 4.2) * step(0.1, 0.3, t);
  const root = cone(x, y, z, w.o, add(w.o, w.d, 1.6), 0.4, 0.12);
  return melt(hypot(max(d + 0.12, 0), n - bow) - 0.12, root, 0.3);
};
const wingW = (w, a) => (p) => { const [h] = inWing(w, p), k = step(w.L * 0.2, w.L * 0.75, h), c = step(0.7, 0, h); return [['chest', c], [a + 'aR', (1 - c) * (1 - k)], [a + 'bR', (1 - c) * k]]; };

// ---------------------------------------------------------------- привязка к костям, шерсть

const armK = PIT.share;
/// Ближайшая прядь: куда лежит и место вдоль неё (0 — корень, 1 — кончик).
const nearest = (p, list, far) => { let best = far, v = null; for (const s of list) { if (hypot(...sub(p, s.mid)) - s.far > best) continue; for (let i = 0; i < 4; i++) { const d = cone(...p, s.p[i], s.p[i + 1], s.w[i], s.w[i + 1]); if (d < best) { const e = sub(s.p[i + 1], s.p[i]); best = d; v = [norm(e), (i + clamp(dot(sub(p, s.p[i]), e) / dot(e, e))) / 4]; } } } return v; };
const tip = (list, bare) => (p) => [nearest(p, list, 0.4)?.[1] ?? bare, 0];
const bodyW = (p) => {
  const q = [abs(p[0]), p[1], p[2]], s = side(p), k = armK(q), n = step(9.0, 10.0, p[2]) * 0.6;
  return chain(p, ['hips', 'spine', 'chest'], [[0, 0, 5.4], [0, 0, 7.0]], [[0, 0, 1], [0, 0, 1]], [0.9, 1.0]).map(([m, w]) => [m, w * (1 - k) * (1 - n)]).concat([['neck', (1 - k) * n]],
    chain(q, ['arm' + s, 'fore' + s], [ELBOW], [bend(SHOULDER, ELBOW, WRIST)], [0.6]).map(([m, w]) => [m, w * k]));
};
const legW = (p) => { const h = step(5.4, 4.4, p[2]); return [['hips', 1 - h], ...chain(p, ['thighR', 'shinR', 'footR'], [KNEE, [ANKLE[0], ANKLE[1], 1.0]], [bend(HIP, KNEE, ANKLE), [0, 0, -1]], [0.55, 0.35]).map(([m, w]) => [m, w * h])]; };
const BODYFUR = [...BELLY, ...ARMFUR], lie = (list) => (p) => nearest(p, list, 0.4)?.[0] ?? [0, 0, -1];
const headW = (p) => { const n = step(10.4, 9.4, p[2]) * step(2.4, 1.6, hypot(p[0], p[1])); return [['neck', n], ['head', 1 - n]]; };
const headFlow = (p) => nearest(p, HEADFUR, 0.3)?.[0] ?? norm(add(sub(p, [0, 5.5, 11.6]), [0, -1, 0]));

// ---------------------------------------------------------------- части

const M = { HEAD: 0, BODY: 1, PAW: 2, FOOT: 3, FORE: 4, HIND: 5, ANT: 6 };
const wingPart = (name, mat, w, a) => ({ name, mat, sdf: sheet(w), lo: [0.2, -4.6, 0.3], hi: [11.5, 0.2, 11.6], cell: 0.175, bones: wingW(w, a), twin: true, aux: (p) => inWing(w, p).slice(0, 2).map((c) => clamp(c, -9.9, 9.9)) });
const PARTS = [
  { name: 'голова', mat: M.HEAD, head: true, sdf: head, lo: [-6.6, -5.8, 7.4], hi: [6.6, 5.6, 17.6], cell: 0.148, bones: headW, flow: headFlow, aux: tip(HEADFUR, 0.62) },
  { name: 'глаза', mat: MAT.EYE, head: true, sdf: eyes, lo: [-4.6, 0.6, 10.3], hi: [4.6, 4.4, 15.4], cell: 0.25, bones: only('head') },
  { name: 'тело', mat: M.BODY, sdf: body, lo: [-6.6, -4, 2.2], hi: [6.6, 4.4, 10.7], cell: 0.152, bones: bodyW, flow: lie(BODYFUR), aux: tip(BODYFUR, 0.4) },
  { name: 'штанина', mat: M.BODY, sdf: leg, lo: [-0.6, -3, 0.7], hi: [4.6, 3.4, 6.5], cell: 0.152, bones: legW, twin: true, flow: lie(LEGFUR), aux: tip(LEGFUR, 0.4) },
  { name: 'пелерина', mat: M.BODY, sdf: cape, lo: [-6, -5.6, 4], hi: [6, 5.8, 11.2], cell: 0.165, bones: (p) => { const n = step(8.8, 10.2, p[2]) * 0.6; return [['chest', 1 - n], ['neck', n]]; }, flow: lie(RUFF), aux: tip(RUFF, 0.5) },
  wingPart('крыло переднее', M.FORE, FORE, 'f'), wingPart('крыло заднее', M.HIND, HIND, 'h'),
  { name: 'ус', mat: M.ANT, tiny: true, sdf: stem, lo: [0.5, 0, 14.4], hi: [9.7, 2.3, 20.9], cell: 0.1, bones: antW, twin: true },
  { name: 'перья усов', mat: M.ANT, tiny: true, thin: true, mesh: () => hairs(BARBS, 0.075), bones: antW },
  { name: 'кисть', mat: M.PAW, sdf: HAND.sdf, lo: [3.6, -1.6, 1.4], hi: [8, 3.2, 6], cell: 0.125, bones: HAND.bones, twin: true, flow: () => F, aux: HAND.local },
  { name: 'ступня', mat: M.FOOT, sdf: FEET.sdf, lo: [0.3, -1.8, -0.3], hi: [3.5, 3.4, 2.4], cell: 0.14, bones: FEET.bones, twin: true, flow: () => [0, 1, 0] },
  ...PISTOL,
];

// ---------------------------------------------------------------- краска

const v3 = (p) => `vec3(${p.map((c) => c.toFixed(3))})`, n3 = (c) => c.toFixed(3);
const glsl = {
  common: `
const vec3 EYE=${v3(EYE)};
vec3 inEye(vec3 p){vec3 r=vec3(abs(p.x),p.yz)-EYE;r.xy=vec2(r.x*${n3(cos(YAW))}-r.y*${n3(sin(YAW))},r.x*${n3(sin(YAW))}+r.y*${n3(cos(YAW))});return vec3(r.x*${n3(cos(LEAN))}-r.z*${n3(sin(LEAN))},r.y,r.x*${n3(sin(LEAN))}+r.z*${n3(cos(LEAN))});}
float rimEye(vec3 p){vec3 e=inEye(p);return e.y<-.45?2.: (length(e.xz/${`vec2(${n3(EYE_R[0])},${n3(EYE_R[2])})`})-.9)*1.8;}
float grin(vec2 p){return max(max(p.y-11.-.32*p.x*p.x,10.98-.86*(1.-p.x*p.x/.5184)-p.y),abs(p.x)-.72)*.8;}
`,
  furry: [0, 1],
  pen: `float pen(vec3 r,int m,float w){if(m==0)w*=mix(.2,.85,ss(.05,.32,length((r-vec3(0.,.2,12.4))/vec3(4.05,3.6,3.35))-1.));if(m==1)w*=mix(.12,.75,ss(.5,1.5,length(vec3(abs(r.x),r.yz)-${v3(add(WRIST, F, 0.3))})));if(m==0&&r.y>1.)w=mix(-.1,w,ss(.16,.6,min(rimEye(r),r.y>2.4?grin(r.xz)*1.3:1.)));if(m==6)w*=.42;if(m==4||m==5)w*=.85;if(m==2){vec3 e=vec3(abs(r.x),r.yz)-${v3(WRIST)};float a=dot(e,${v3(F)});w*=.85*ss(.1,.8,a)*(1.-.85*ss(.0,.3,dot(e,${v3(HAND.N)}))*ss(1.7,1.3,a));}return w;}`,
  paint: `
/// Пух: кремовый, у корней сиреневато-серый; мазки длинные, вдоль пряди.
float silk(vec3 p,float k){float s=0.;p+=(noise(p*.8)-.5)*.3;for(int i=-7;i<=7;i++)s+=noise(p*k+f*float(i)*.95);return clamp((s/15.-.5)*4.6+.5,0.,1.);}
void down(){
 fur=true;h=mix(silk(q,9.),silk(q+7.,4.),.35);
 float root=mat>1?0.:ss(.62,.12,aux.x+(h-.5)*.5),deep=ss(.03,.4,-dent),d=dot(n,uKey);
 float near=mat==1?ss(7.,4.5,length(uEye-vPos))*ss(3.4,2.4,length(q.xy))*ss(7.,8.5,q.z):0.;ao=max(ao,near*.75);root*=1.-near*.7;deep*=1.-.6*near; // вниз из глаз: ворот не в тени от скрытой головы
 c=mix(C(0xfaeed6),C(0xe2d0bb),ss(.48,.2,h)*.6);c=mix(c,C(0xfffaec),ss(.55,.75,h)*.8);c=mix(c,C(0xbda7a4),root*.5);c=mix(c,C(0xa893a0),deep*.6);
 // пух просвечивает: тень светлее и теплее, чем у кожи
 c*=mix(vec3(1.42,1.32,1.24),vec3(.98),ss(-.12,.12,d));ao=mix(ao,1.,.3);
 // тонкие штрихи у корней
 c=mix(c,C(0x7d6470),ss(.36,.2,silk(q+3.,12.))*max(root,deep)*.6);
 h=max(h,.33);soft=.5;fold=vec2(.3,.8);foldK=.6;foldH=.5;ridge=.5;rimT=.02;rimK=.7;}
void leaf(float L,float lead,float trail){
 float t=clamp(aux.x/L,0.,1.),s=aux.y,k=pow(t,s>0.?.8:1.45),W=(s>0.?lead:trail)*sqrt(max(1.-(2.*k-1.)*(2.*k-1.),0.)),e=min(W-abs(s),(L-aux.x)*1.2);
 c=mix(C(0xf0dfb6),C(0xdcc494),ss(.3,.75,noise(vec3(aux*.6,2.))));c=mix(c,C(0xb99a74),ss(.35,0.,t)*.7);
 // жилки от корня веером, у края развилка
 float a=atan(s,aux.x+1.6),v=line(fract(a*7.5+.12*noise(vec3(aux*.8,1.)))-.5,.028)*ss(.12,.25,t)*(1.-ss(.9,.5,e)*.0);
 v=max(v,line(fract(a*15.)-.5,.045)*ss(.62,.72,t)*.7);c=mix(c,C(0x8f7355),v*.8);
 // кайма и бахрома
 float band=cut(.62+.12*sin(aux.x*4.)-e)*ss(.2,.4,t);c=mix(c,C(0xb39870),band*.75);float hem=cut(.24-e);c=mix(c,C(0xfaf0d6),hem);ink=max(ink,line(fract((s>0.?aux.x:aux.x*1.1+s*.4)*3.2)-.5,.09)*hem*.55);ink=max(ink,line(e-.25,.022)*ss(.15,.3,t)*.8);
 // пятна-глазки
 vec4 S[4]=vec4[4](vec4(.66*L,-.42*trail,1.25,.95),vec4(.43*L,-.2*trail,.72,.52),vec4(.5*L,.3*lead,.62,.42),vec4(.84*L,-.1*trail,.5,.4));
 for(int i=0;i<4;i++){vec2 r=(aux-S[i].xy)/S[i].zw;float l=length(r)+.08*(n1-.5),z=min(S[i].z,S[i].w);
  c=mix(c,C(0x7d6e78)*(.85+.3*n2),1.-cut((l-1.)*z));if(i==0||i==1){c=mix(c,C(0x3a3036),1.-cut((l-.5)*z));c=mix(c,C(0xf3b25a),line((l-.62)*z,.05));c=mix(c,C(0xfff3d6),1.-cut((length(r-vec2(-.12,.18))-.17)*z));}
  ink=max(ink,line((l-1.)*z,.03)*.85);}
 soft=.45;rimK=.8;foldK=.25;gloss=0.;}
bool paint(){
 if(mat==0){down();
  vec3 p=q;float e=rimEye(p),x=abs(p.x);
  if(p.y>1.){
   c=mix(c,C(0xc9ab7c),ss(.55,.0,e)*.55);ink=max(ink,1.-ss(.03,.1,e));foldK*=ss(.2,.6,e);
   float g=grin(p.xz);
   if(p.y>2.4&&g<.3){ink=max(ink,line(g-.02,.055));if(g<.0){c=mix(C(0x6a1f2c),C(0xd9685a),cut(10.62-p.z-.5*x*x));fur=false;h=.5;rimK=0.;}}
   // уголки улыбки и румянец
   float m=p.z-11.-.32*x*x;ink=max(ink,line(m,.045)*step(.66,x)*step(x,1.02)*step(2.4,p.y));
   c=mix(c,C(0xf0b08a),ss(.95,.2,length((vec3(x,p.yz)-vec3(1.75,3.4,10.75))*vec3(1.,.4,1.3)))*.5);
  }}
 else if(mat==1)down();
 else if(mat==2){down();fold=vec2(.3,.7);c=mix(c,C(0xc4aca0),ss(.42,.24,silk(q+5.,13.))*ss(.3,-.2,aux.y)*.75);c=mix(c,C(0xe7c9a4),cut(aux.y-.46+.12*n1)*ss(.2,.4,aux.x)*.8);c=mix(c,C(0xd8bd8c),ss(1.9,3.,aux.x)*.35);}
 else if(mat==3){down();fold=vec2(.1,.26);c=mix(c,C(0xc9a878),ss(.3,.0,q.z)*.6);c=mix(c,C(0xd3b685),ss(1.2,2.4,q.y)*.5);}
 else if(mat==4)leaf(${n3(FORE.L)},${n3(FORE.lead)},${n3(FORE.trail)});
 else if(mat==5)leaf(${n3(HIND.L)},${n3(HIND.lead)},${n3(HIND.trail)});
 else if(mat==6){c=mix(C(0xf4e3b8),C(0xdcbd7c),n1);soft=.2;rimK=.6;}
 else if(mat==20){
  // чёрный лаковый глаз: сверху окно, снизу рыжая луна и синева
  vec3 e=inEye(q);float sx=sign(q.x);vec2 k=vec2(e.x*sx/${n3(EYE_R[0])},e.z/${n3(EYE_R[2])}),g=vec2(uGaze.x,uGaze.y)*.35;
  c=mix(C(0x17121c),C(0x2c2338),ss(.2,-.9,k.y));c=mix(c,C(0x3d4f6a),ss(.55,.95,length(k-vec2(.0,.12)))*ss(.2,-.8,k.y)*.7);
  // отблеск луны — серпик по нижнему краю
  vec2 m=k-g*.4;float d=max(length(m-vec2(.02,.0))-.8,.72-length(m-vec2(-.03,.14)));c=mix(c,mix(C(0xf2701c),C(0xffb347),ss(-.5,-.75,m.y)),(1.-cut(d*1.6))*ss(-.15,-.35,m.y));
  c=mix(c,vec3(1.),1.-cut((length((k-g*.6-vec2(.2,.42))*vec2(1.,.82))-.24)*1.6));c=mix(c,vec3(1.),1.-cut((length(k-g*.6-vec2(-.22,.2))-.075)*1.6));
  float l=mix(1.2,-1.05,uGaze.z);c=mix(c,mix(C(0xe9d6ac),C(0xcdb283),n1),cut(k.y-l+.18*k.x*k.x));c=mix(c,INK,line(k.y-l+.18*k.x*k.x,.05)*step(.02,uGaze.z));
  c=mix(c,INK,ss(.8,.87,length(k)));done=true;}
 else return false;
 return true;}`,
};

export default {
  key: 'mol', name: 'Пушок', alt: 'Моль Пушок', rig, parts: PARTS, glsl,
  page: {
    mid: 9.4, face: 12.6, eye: [0, 0.4, 2.6],
    pace: { walk: { cycle: 1.1, reach: 3.2, stance: 0.6 }, run: { cycle: 0.7, reach: 4.6, stance: 0.3 }, sneak: { cycle: 1.35, reach: 2.8, stance: 0.62 } },
    /// Ноги болтаются под порхающим: `y` — отнесены назад, `k` — размах.
    float(o, ph, y, k, a) {
      for (const [s, d] of [['R', 0], ['L', 0.5]]) { const u = (ph + d) * TAU; Object.assign(o, { ['F' + s + 'x']: 1.6, ['F' + s + 'y']: y + k * cos(u), ['F' + s + 'z']: 0.25 + 0.45 * k * max(sin(u), 0), ['F' + s + 'a']: a + 0.2 * sin(u), ['F' + s + 'w']: 0.12, ['F' + s + 'k']: 0.3 }); }
      return o;
    },
    /// Хвоста нет: tc — раскрыты ли крылья (0 — плащ, 1 — порхает), tp — взмах вверх, tu — запахнут.
    moves: {
      idle(t) {
        const p = idle(t), k = (t * 0.12 + 0.25) % 1, up = step(0.6, 0.7, k) * step(0.95, 0.85, k), b = sin(t * 2.1);
        // время от времени тянется к луне: на носки, лапка вверх, крылья раскрыты
        return blend({ ...p, tc: 0.04 + 0.03 * b, tp: 0, tu: 0.1, gp: 0.12 + 0.02 * b, er: 0.05 * b, ARz: -2.3 + b * 0.1, ALz: -1.8 - b * 0.1, ARx: 1.9, ALx: 1.8, ARy: 2.3 },
          { ...p, hz: 0.1 + 0.08 * b, hp: 0.05, sp: 0.1, sw: 0.25, gp: 0.36, gw: -0.05, tc: 0.9, tp: 0.2, tu: 0, er: 0.15, FRa: -0.7, FLa: -0.7, FRy: 0.1, FLy: 0.3, ARx: 1.0, ARy: 2.6, ARz: 3.0 + 0.2 * b, pRz: -0.6, cR: 0.1, ALx: 2.2, ALy: 1.2, ALz: -2.0, cL: 0.3 }, up);
      },
      walk(ph, a) {
        const u = ph * TAU * 2, c = cos(u), o = { hz: -0.15, up: 0.75 - 0.5 * c, hp: -0.1, sp: -0.04, hr: 0.06 * sin(ph * TAU), gp: 0.14 + 0.04 * c, er: 0.12 - 0.06 * c, tc: 0.85, tp: 0.05, tu: 0, sq: 1 + 0.02 * c };
        for (const [s, d] of [['R', 0], ['L', 0.5]]) { const w = cos((ph + d) * TAU); Object.assign(o, { ['A' + s + 'x']: 2.4, ['A' + s + 'y']: 1.4 - 0.7 * w, ['A' + s + 'z']: -1.9 + 0.3 * c, ['c' + s]: 0.45 }); }
        return pose(a.rig.page.float(o, ph, 0.1, 1.1, -0.55));
      },
      run(ph, a) {
        const u = ph * TAU * 2, c = cos(u), o = { hz: 0, up: 2.1 - 0.65 * c, hp: -0.55, sp: -0.1, hr: 0.09 * sin(ph * TAU), gp: 0.06 + 0.05 * c, er: 0.35 - 0.08 * c, tc: 1, tp: 0.12, tu: 0, sq: 1.02 };
        // тянется лапками вперёд, к луне
        for (const [s, d] of [['R', 0], ['L', 0.5]]) { const w = cos((ph + d) * TAU); Object.assign(o, { ['A' + s + 'x']: 1.5, ['A' + s + 'y']: 3.6 - 0.8 * w, ['A' + s + 'z']: 0.9 - 0.5 * w, ['p' + s + 'z']: -0.9, ['c' + s]: 0.3 }); }
        return pose(a.rig.page.float(o, ph, -1.9, 0.9, -1.2));
      },
      crouch(t, ph, move) { return { ...crouch(t, ph, move), tc: 0.1 * move, tp: 0, tu: 1, er: 0.35 }; },
    },
    tune(p, a) {
      const s = a.shot?.name, k = a.shot ? step(0, 0.12, a.shot.t) * step(SHOTS[s], SHOTS[s] - 0.2, a.shot.t) : 0;
      if (s) return { ...p, tp: mix(p.tp, 0.05, k), tu: mix(p.tu, 0, k), tc: mix(p.tc, { dash: 0.45, jump: 1, push: 0.75 }[s], k) };
    },
    own(q, p, g) { q.er = -1.05 + p.er * 0.3; q.tc = 0; q.tu = 0; q.tp = 0; return q; },
    drive(put, { Q, B, p, d, actor }) {
      const o = clamp(p.tc), w = 21, flap = sin(d.t * w), late = sin(d.t * w - 0.9), shake = sin(d.t * 47) * 0.012 * (1 - o), v = clamp((d.hv?.[2] ?? 0) * 0.02, -0.3, 0.3) * (1 - o);
      for (const s of 'RL') {
        const m = s === 'R' ? 1 : -1, y = (a) => turn([0, 1, 0], m * a), z = (a) => turn([0, 0, 1], m * a), C = Q[B.chest];
        // плащ: почти отвесно и чуть вперёд; порхает: в стороны, машет вокруг спины
        put(B['fa' + s], qmul(C, qmul(z(mix(0.16 + 0.3 * p.tu, -0.6 + 0.48 * flap, o) + shake), y(mix(0.02 + 0.36 * p.tu - v, -0.78 - p.tp, o)))));
        put(B['fb' + s], qmul(Q[B['fa' + s]], z(mix(0.1 + 0.25 * p.tu, 0.3 * late, o) - shake)));
        put(B['ha' + s], qmul(C, qmul(z(mix(0.1 + 0.2 * p.tu, -0.5 + 0.4 * late, o) - shake), y(mix(0.02 + 0.1 * p.tu - v, -0.4 - p.tp * 0.5, o)))));
        put(B['hb' + s], qmul(Q[B['ha' + s]], z(mix(0.06 + 0.2 * p.tu, 0.25 * sin(d.t * w - 1.6), o))));
        // усы живые: кончик отстаёт
        const e = d.ear[0] * (actor.hat ? 0.25 : 1), er = p.er * (actor.hat ? 0.2 : 1);
        put(B['ear' + s], qmul(Q[B['ear' + s]], euler(0.05 * sin(d.t * 1.7 + m), 0, m * 0.05 * sin(d.t * 1.3))));
        put(B['an' + s], qmul(Q[B['ear' + s]], euler(e * 0.9 + 0.09 * sin(d.t * 2.3 + m * 0.7) + er * 0.35, -m * (0.07 * sin(d.t * 1.9) - e * 0.3), 0)));
      }
    },
  },
};
