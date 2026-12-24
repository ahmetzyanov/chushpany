// Висяк — летучая мышь с чердака: уши больше головы, пятачок, клыки, крылья плащом. Не бегает, а летит над самой землёй.
import { min, max, abs, hypot, sin, cos, exp, atan2, PI, clamp, mix, step, add, sub, dot, cross, norm, melt, carve, egg, cone, tuft, tufts, shag, SPIKE, flip, side, only, bend, chain, hairs, skeleton, paws, feet, PISTOL, MAT } from './kit.mjs';

// ---------------------------------------------------------------- суставы

const HEAD = [0, 0.1, 9.9];
const SHOULDER = [2.1, 0, 8.7], ELBOW = [4.2, -0.5, 6.9], WRIST = [5.75, 0.4, 5.1];
const HIP = [1.2, 0, 5.2], KNEE = [2.0, 0.55, 3.2], ANKLE = [1.95, -0.25, 0.95], BALL = [1.95, 1.2, 0.4];
const EAR = [2.0, -0.6, 14.6], EAR_TIP = [5.3, -1.3, 22.3];
const HAND = paws({ elbow: ELBOW, wrist: WRIST, size: 0.9 }), { F } = HAND;
const FEET = feet({ ankle: ANKLE, ball: BALL, size: 0.92, toes: [[-1.05, 2.3, 0.4], [-0.36, 2.75, 0.43], [0.36, 2.7, 0.43], [1.05, 2.2, 0.39]], r: [0.38, 0.95, 0.43] });

/// Крыло растёт из-за плеча отдельно от руки: плечо, локоть, запястье с когтем, три спицы и низ у бока. Лежит почти в плоскости.
const back = (x) => -1.5 - 1.5 * (1 - exp(-max(x - 1.0, 0) / 2.6));
const at = (x, z) => [x, back(x), z];
const WA = at(1.0, 9.2), WE = at(3.4, 9.5), WW = at(6.6, 12.9), LOW = at(1.1, 4.9);
const TIPS = [at(12.0, 8.0), at(10.4, 3.9), at(6.9, 2.4)];
const WINGS = [['wa', 'chest', WA], ['wb', 'wa', WE], ['wc', 'wb', WW], ['wd', 'wb', WW], ['we', 'wb', WW]];
const rig = skeleton({
  at: { hips: [0, 0, 5.3], spine: [0, 0, 6.3], chest: [0, 0, 7.6], neck: [0, -0.1, 9.3], head: HEAD, ear: EAR, shoulder: SHOULDER, elbow: ELBOW, wrist: WRIST, hip: HIP, knee: KNEE, ankle: ANKLE, ball: BALL },
  hand: HAND, heel: [1.95, -1.5, 0],
  extra: ['R', 'L'].flatMap((s) => WINGS.map(([name, parent, p]) => ({ name: name + s, parent: parent === 'chest' ? parent : parent + s, at: s === 'R' ? p : flip(p) }))),
});

// ---------------------------------------------------------------- клочья

const each = (list) => list.flatMap(([a, b, c, r]) => [tuft(a, b, c, r, 0.03, SPIKE), tuft(flip(a), flip(b), flip(c), r, 0.03, SPIKE)]);
/// Клок — пучок: главный и два помельче, вразлёт.
const bunch = (list) => list.flatMap(([a, b, c, r], i) => {
  const len = hypot(...sub(c, a)), out = norm(cross(sub(c, a), [0.3, 1, 0.2])), k = (n) => 0.8 + 0.4 * sin(i * 5.1 + n * 2.7);
  const one = (s, l, w) => [a, b, c].map((p, j) => add(add(a, sub(p, a), j ? l : 1), out, s * len * [0.1, 0.22, 0.36][j])).concat(w * r);
  return [[a, b, c, r * 0.92], one(k(1), 0.72, 0.62), one(-k(2), 0.66, 0.58)];
});

// ---------------------------------------------------------------- голова

const EYE = [1.72, 2.45, 13.05], EYE_R = 1.55;
const CHEEKS = each(bunch([
  [[2.7, 0.6, 13.3], [4.1, -0.1, 13.3], [5.2, -1.2, 13.0], 0.8],
  [[2.8, 0.8, 12.1], [4.4, 0.3, 11.8], [5.6, -0.7, 11.1], 1.0],
  [[2.5, 1.0, 11.0], [3.9, 0.8, 10.3], [4.8, 0.0, 9.3], 0.95],
  [[1.9, 1.4, 10.2], [2.8, 1.4, 9.3], [3.2, 0.8, 8.3], 0.8],
]));
const CREST = [
  [[0.1, 1.7, 15.0], [0.45, 1.8, 16.5], [0.15, 0.9, 18.1], 0.85], [[0.7, 1.2, 14.9], [1.1, 1.1, 16.0], [1.2, 0.3, 17.0], 0.6],
  [[-0.6, 1.3, 14.9], [-1.0, 1.2, 16.1], [-1.1, 0.4, 17.3], 0.62], [[0.1, 0.0, 15.2], [0.3, -0.6, 16.5], [0.4, -1.9, 17.6], 0.85],
].map(([a, b, c, r]) => tuft(a, b, c, r, 0.03, SPIKE));

/// Ухо: вогнутый лист. Наружный край выпуклый, внутренний прямее. Оси: s — к темени, n — вперёд, t — вдоль.
const earT = norm(sub(EAR_TIP, EAR)), earLen = hypot(...sub(EAR_TIP, EAR));
const earN = norm(sub([0.42, 0.9, 0], earT.map((c) => c * dot([0.42, 0.9, 0], earT)))), earS = cross(earT, earN);
const earAt = (x, y, z) => { const r = [x - EAR[0], y - EAR[1], z - EAR[2]]; return [dot(r, earS), dot(r, earN), dot(r, earT)]; };
const earW = (s, t) => (s < 0 ? 2.9 : 1.95) * sin(PI * clamp(0.2 + 0.8 * t / earLen)) ** 0.95;
const ear = (x, y, z) => {
  const [s, n, t] = earAt(x, y, z), w = max(earW(s, t), 0.02), th = mix(0.34, 0.16, clamp(abs(s) / w)) * mix(1, 0.8, clamp(t / earLen));
  const mid = 0.17 * s * s - 0.25;
  return (hypot(max(abs(s) - w + th, 0), (n - mid) * 0.85, max(-t - 0.4, 0), max(t - earLen + 0.1, 0)) - th) * 0.8;
};
const inEar = (s, n, t) => add(add(add(EAR, earS, s), earN, n), earT, t);
const TRAGUS = each([[inEar(-0.1, 0.1, 0.4), inEar(-0.35, 0.55, 1.7), inEar(-0.2, 0.35, 2.9), 0.55]]);
const EAR_FUR = each([
  [inEar(0.95, 0.2, 0.0), inEar(0.85, 0.85, 1.1), inEar(1.05, 0.8, 2.2), 0.55], [inEar(-1.1, 0.1, 0.0), inEar(-1.25, 0.8, 0.8), inEar(-1.6, 0.9, 1.7), 0.5],
]);

const bare = (x, y, z) => melt(egg(x, y, z, 0, 0, 12.4, 3.7, 3.45, 3.1), egg(abs(x), y, z, 2.0, 0.9, 11.3, 2.1, 2.2, 1.8), 1.2);
/// Затылок: пряди черепицей от макушки к шее.
const NAPE = shag(bare, { mid: [0, 0, 12.2], from: 0.6, to: 2.65, lift: 0.6, len: 2.7, r: 0.7, gap: 1.38, seed: 9, keep: (p) => p[1] < -0.4 && ear(abs(p[0]), p[1], p[2]) > 0.35 });
/// Пасть: угол вокруг морды, середина и полувысота раскрытия.
const JAW = 1.4, GRIN = 1.04;
const round = (x, y) => atan2(abs(x), max(y - JAW, 0.05));
const grin = (a) => 10.3 + 1.05 * a * a, gape = (a) => (a > GRIN ? -1 : 0.72 * (1 - (a / GRIN) ** 2) ** 0.6 - 0.02);
const lip = (x, y, z) => { const a = round(x, y); return abs(z - grin(a)) - gape(a); };
const skull = (x, y, z) => {
  const a = abs(x);
  let d = egg(x, y, z, 0, 0, 12.4, 3.7, 3.45, 3.1);
  d = melt(d, egg(a, y, z, 2.0, 0.9, 11.3, 2.1, 2.2, 1.8), 1.2);
  d = melt(d, cone(x, y, z, [0, 2.4, 11.35], [0, 4.5, 11.55], 1.8, 1.2), 1.1);
  d = melt(d, egg(a, y, z, 0.85, 4.35, 11.3, 1.05, 1.1, 0.72), 0.5);
  d = melt(d, egg(x, y, z, 0, 3.0, 9.5, 1.75, 1.85, 0.85), 0.6);
  d = melt(d, cone(x, y, z, [0, 3.0, 12.8], [0, 5.0, 12.3], 0.8, 0.68), 0.7);
  d = melt(d, hypot(a - EYE[0], y - EYE[1], z - EYE[2]) - EYE_R - 0.18, 0.45);
  d = melt(d, cone(a, y, z, [0.42, 3.95, 13.2], [2.95, 2.15, 14.45], 0.6, 0.12), 0.6);
  d = tufts(x, y, z, CHEEKS, d, 0.4);
  d = tufts(x, y, z, CREST, d, 0.35);
  d = tufts(x, y, z, NAPE, d, 0.2);
  d = melt(d, melt(ear(a, y, z), cone(a, y, z, inEar(0, -0.5, -0.9), inEar(0, -0.45, 1.6), 1.15, 0.45), 0.5), 0.6);
  d = tufts(x, y, z, TRAGUS, d, 0.15);
  d = tufts(x, y, z, EAR_FUR, d, 0.2);
  // складки на пятачке сверху
  d = carve(d, cone(a, y, z, [0.1, 4.95, 12.98], [0.75, 4.35, 12.95], 0.07, 0.05), 0.12);
  return d;
};
const slit = (a, y, z) => {
  const ex = a - EYE[0], ez = z - EYE[2];
  return max(ez - 0.3 - 0.5 * ex, -ez - 0.86 + 0.08 * ex, ex - 1.42 + 0.24 * (ez - 0.45) ** 2, hypot(ex, y - EYE[1], ez) - EYE_R - 0.3, EYE[1] - y);
};
const head = (x, y, z) => {
  let d = skull(x, y, z);
  if (y > 1.4 && z < 13 && abs(x) < 3.6 && d > -1.8 && d < 1) d = carve(d, max(lip(x, y, z), -1.3 - d, 1.5 - y), 0.09);
  d = carve(d, slit(abs(x), y, z), 0.1);
  return melt(d, cone(x, y, z, [0, 0, 9.0], [0, 0.1, 11.0], 1.4, 1.7), 0.5);
};
const nose = (x, y, z) => {
  let d = melt(egg(x, y - 0.18 * (z - 12.2), z, 0, 5.5, 12.15, 0.98, 0.42, 0.74), egg(x, y, z, 0, 5.4, 12.68, 0.5, 0.42, 0.42), 0.3);
  return carve(d, egg(abs(x), y, z, 0.4, 5.95, 12.1, 0.2, 0.4, 0.3), 0.1);
};
const eyes = (x, y, z) => hypot(abs(x) - EYE[0], y - EYE[1], z - EYE[2]) - EYE_R;
/// Место на морде под углом `a` на высоте `z`, утопленное на `deep`: оттуда растут клыки.
const gum = (a, z, deep) => { let r = 6; const p = () => [sin(a) * r, JAW + cos(a) * r, z]; while (r > 0.5 && skull(...p()) > -deep) r -= 0.02; return p(); };
const fang = (a, up, long, r) => { const z = grin(a) + up * gape(a), g = gum(a, z + up * 0.15, 0.42); return [add(g, [0, 0, up * 0.25]), add(g, [0, 0.1, -up * long * 0.45]), add(g, [-g[0] * 0.05, 0.02, -up * long]), r]; };
const FANGS = each([fang(0.5, 1, 1.1, 0.33), fang(0.2, 1, 0.42, 0.2), fang(0.78, 1, 0.45, 0.2), fang(0.36, -1, 0.72, 0.24)]);
/// Паутинка в верхнем углу левого уха: лучи от кончика и провисшие дуги.
const WEB = (() => {
  const on = (u, k) => { const t = 7.3 - k * (3.6 - 0.7 * abs(u)), w = min(earW(u, t), 1.9) * 0.95; return flip(inEar(u * w, 0.17 * w * w + 0.02, t)); }, U = [-1, -0.5, 0, 0.5, 1], out = [];
  for (const u of U.slice(1, 4)) out.push([on(u, 0), on(u, 0.5), on(u, 1.05)]);
  for (const k of [0.3, 0.52, 0.74, 0.95]) for (let i = 0; i < 4; i++) { const [a, b] = [on(U[i], k), on(U[i + 1], k)]; for (const [p, q] of [[a, b], [b, a]]) { const m = on((U[i] + U[i + 1]) / 2, k - 0.09); out.push([p, add(add(p, sub(m, p), 0.55), [0, 0, 0]), m]); } }
  return out;
})();

// ---------------------------------------------------------------- тело

const trunk = (x, y, z) => {
  const a = abs(x);
  let d = egg(x, y, z, 0, 0.0, 8.4, 2.3, 1.85, 1.75);
  d = melt(d, egg(x, y, z, 0, 0.15, 6.6, 1.95, 1.65, 1.9), 0.9);
  d = melt(d, egg(x, y, z, 0, -0.1, 5.2, 1.85, 1.6, 1.25), 0.7);
  return melt(d, egg(a, y, z, 1.6, -0.1, 8.9, 1.05, 1.1, 0.95), 0.5);
};
const arm = (a, y, z) => {
  let d = cone(a, y, z, SHOULDER, ELBOW, 1.02, 0.7);
  d = melt(d, egg(a, y, z, 3.0, -0.05, 8.0, 0.95, 0.9, 0.85), 0.4);
  d = melt(d, cone(a, y, z, ELBOW, WRIST, 0.76, 0.64), 0.35);
  return melt(d, egg(a, y, z, 4.65, -0.2, 6.35, 0.85, 0.88, 0.85), 0.4);
};
const leg = (a, y, z) => {
  let d = cone(a, y, z, HIP, KNEE, 1.32, 0.86);
  d = melt(d, cone(a, y, z, KNEE, [ANKLE[0], ANKLE[1], 1.2], 0.84, 0.6), 0.35);
  return melt(d, egg(a, y, z, 1.98, 0.02, 2.5, 0.75, 0.82, 0.8), 0.3);
};
/// Ворот в два ряда, спереди длиннее; клочья на локтях и бёдрах.
const RUFF = [];
for (const [j, n] of [[0, 15], [1, 12]]) for (let i = 0; i < n; i++) {
  const t = (i + j * 0.5) / n * 2 * PI, k = 0.5 + 0.5 * cos(t), l = 1 + 0.22 * sin(i * 4.7 + j * 2.1), s = [sin(t), cos(t), 0], z = 9.9 - j * 0.15;
  const r = (q) => [s[0] * q * 1.08, s[1] * q * 0.95, 0];
  RUFF.push(tuft(add(r(1.35), [0, 0, z]), add(r(2.5 + 0.15 * j), [0, 0, z - 0.9 * l]), add(r(2.7 - 0.45 * k * (1 - j)), [0, 0, z - (2.1 + 1.3 * k - 0.7 * j) * l]), 0.95 - 0.1 * j, 0.03, SPIKE));
}
const SHAG = each([
  [[4.1, -0.7, 7.1], [4.6, -1.6, 7.1], [4.9, -2.6, 6.7], 0.5], [[3.6, -0.6, 7.6], [4.0, -1.5, 7.7], [4.3, -2.3, 7.5], 0.42],
  [[1.9, 0.0, 4.9], [2.9, -0.2, 4.5], [3.5, -0.5, 3.7], 0.62], [[1.6, -0.9, 4.8], [2.1, -1.8, 4.3], [2.3, -2.4, 3.4], 0.62], [[0.5, -1.1, 5.0], [0.6, -2.1, 4.5], [0.6, -2.7, 3.6], 0.6],
  [[2.1, 0.2, 3.2], [2.8, -0.2, 2.9], [3.2, -0.6, 2.3], 0.4], [[0.5, 1.1, 5.0], [0.45, 1.5, 4.3], [0.3, 1.5, 3.6], 0.5],
]);
const body0 = (x, y, z) => { const a = abs(x); return melt(melt(trunk(x, y, z), arm(a, y, z), 0.5), leg(a, y, z), 0.5); };
const body = (x, y, z) => max(tufts(x, y, z, SHAG, tufts(x, y, z, RUFF, body0(x, y, z), 0.25), 0.25), 0.9 - z);

// ---------------------------------------------------------------- крыло

/// Со знаком расстояние до многоугольника в плоскости xz.
const poly = (x, z, v) => {
  let d = 1e9, s = 1;
  for (let i = 0, j = v.length - 1; i < v.length; j = i++) {
    const e = [v[j][0] - v[i][0], v[j][1] - v[i][1]], w = [x - v[i][0], z - v[i][1]], h = clamp((w[0] * e[0] + w[1] * e[1]) / (e[0] ** 2 + e[1] ** 2));
    d = min(d, hypot(w[0] - e[0] * h, w[1] - e[1] * h));
    const c = [z >= v[i][1], z < v[j][1], e[0] * w[1] > e[1] * w[0]];
    if (c.every(Boolean) || !c.some(Boolean)) s = -s;
  }
  return s * d;
};
const flat = (p) => [p[0], p[2]], EDGE = [WA, WE, WW, ...TIPS, LOW].map(flat);
/// Вырезы между спицами: круги, прогиб — доля хорды.
const BITES = [[TIPS[0], TIPS[1], 0.27], [TIPS[1], TIPS[2], 0.27], [TIPS[2], LOW, 0.3]].map(([a, b, k]) => {
  const [p, q] = [flat(a), flat(b)], l = hypot(q[0] - p[0], q[1] - p[1]), s = k * l, R = (l * l / 4 + s * s) / (2 * s), n = [-(p[1] - q[1]) / l, (p[0] - q[0]) / l];
  const o = n[0] * (p[0] - WW[0]) + n[1] * (p[1] - WW[2]) > 0 ? 1 : -1;
  return [(p[0] + q[0]) / 2 + n[0] * o * (R - s), (p[1] + q[1]) / 2 + n[1] * o * (R - s), R];
});
const rim = (x, z) => { let d = poly(x, z, EDGE); for (const [cx, cz, r] of BITES) d = max(d, r - hypot(x - cx, z - cz)); return d; };
const turnOf = (x, z) => atan2(x - WW[0], WW[2] - z), FAN = [...TIPS, LOW].map((p) => turnOf(p[0], p[2]));
/// Перепонка между спицами выгнута назад.
const sheet = (x, z) => {
  const a = turnOf(x, z), l = hypot(x - WW[0], z - WW[2]);
  let k = 0;
  for (let i = 0; i < 3; i++) if (a <= FAN[i] && a > FAN[i + 1]) k = sin(PI * (FAN[i] - a) / (FAN[i] - FAN[i + 1]));
  return back(x) - 0.55 * k * clamp(l / 6);
};
const SPARS = TIPS.map((t, i) => { const k = 0.46 + i * 0.03, m = add(WW, sub(t, WW), k); return [WW, at(m[0] + 0.25, m[2] + 0.12), t]; });
const bones_ = (x, y, z) => {
  let d = melt(cone(x, y, z, WA, WE, 0.46, 0.36), cone(x, y, z, WE, WW, 0.38, 0.3), 0.15);
  d = melt(d, hypot(x - WW[0], y - WW[1], z - WW[2]) - 0.42, 0.2);
  for (const [a, b, c] of SPARS) d = min(d, melt(cone(x, y, z, a, b, 0.26, 0.17), cone(x, y, z, b, c, 0.17, 0.07), 0.05), melt(hypot(x - b[0], y - b[1], z - b[2]) - 0.24, 1, 0.1));
  return d;
};
const wing = (x, y, z) => melt(hypot(max(rim(x, z) + 0.13, 0), (y - sheet(x, z)) * 0.92) - 0.13, bones_(x, y, z), 0.14);
const near = (p, a, b) => cone(...p, a, b, 0, 0);
const wingW = (p) => {
  const w = [['waR', near(p, WA, WE)], ['wbR', near(p, WE, WW)], ['wcR', min(near(p, ...SPARS[0].slice(0, 2)), near(p, ...SPARS[0].slice(1)))], ['wdR', min(near(p, ...SPARS[1].slice(0, 2)), near(p, ...SPARS[1].slice(1)))], ['weR', min(near(p, ...SPARS[2].slice(0, 2)), near(p, ...SPARS[2].slice(1)))]].map(([n, d]) => [n, (d + 0.12) ** -3]);
  const b = (near(p, WA, LOW) + 0.12) ** -3, k = step(8, 5.6, p[2]), all = w.concat([['chest', b * (1 - k)], ['hips', b * k]]), sum = all.reduce((s, [, c]) => s + c, 0);
  return all.map(([n, c]) => [n, c / sum]);
};
const HOOK = [tuft(WW, add(WW, [0.25, 0.25, 1.0]), add(WW, [-0.35, 1.0, 1.9]), 0.3, 0.03)];
const CLAWS = FEET.claws(1.25, 0.19).concat(HAND.claws(1.1, 0.16));

// ---------------------------------------------------------------- привязка к костям, шерсть

const armK = (q) => step(-0.6, 0.6, min(trunk(...q), leg(...q)) - arm(...q)) * step(-0.9, 0.7, dot(sub(q, SHOULDER), norm(sub(ELBOW, SHOULDER))));
const legK = (q) => step(-0.55, 0.55, min(trunk(...q), arm(...q)) - leg(...q)) * step(-0.8, 0.8, dot(sub(q, HIP), norm(sub(KNEE, HIP))));
const nearest = (p, list, far) => { let best = far, v = null; for (const s of list) for (let i = 0; i < 4; i++) { const d = cone(...p, s.p[i], s.p[i + 1], s.w[i], s.w[i + 1]); if (d < best) { best = d; v = norm(sub(s.p[i + 1], s.p[i])); } } return v; };
const bodyW = (p) => {
  const q = [abs(p[0]), p[1], p[2]], s = side(p), k = armK(q), l = legK(q) * (1 - k), t = (1 - k) * (1 - l), n = step(9.2, 10.3, p[2]) * 0.7;
  return chain(p, ['hips', 'spine', 'chest'], [[0, 0, 5.8], [0, 0, 7.3]], [[0, 0, 1], [0, 0, 1]], [0.8, 0.9]).map(([m, w]) => [m, w * t * (1 - n)]).concat([['neck', t * n]],
    chain(q, ['arm' + s, 'fore' + s, 'hand' + s], [ELBOW, add(WRIST, F, 0.1)], [bend(SHOULDER, ELBOW, WRIST), F], [0.6, 0.3]).map(([m, w]) => [m, w * k]),
    chain(q, ['thigh' + s, 'shin' + s, 'foot' + s], [KNEE, [ANKLE[0], ANKLE[1], 1.1]], [bend(HIP, KNEE, ANKLE), [0, 0, -1]], [0.55, 0.4]).map(([m, w]) => [m, w * l]));
};
const bodyFlow = (p) => {
  const q = [abs(p[0]), p[1], p[2]], m = p[0] < 0 ? flip : (v) => v, v = nearest(p, RUFF.concat(SHAG), 0.3);
  if (v) return v;
  if (armK(q) > 0.5) return m(dot(sub(q, ELBOW), bend(SHOULDER, ELBOW, WRIST)) < 0 ? norm(sub(ELBOW, SHOULDER)) : F);
  return norm([p[0] * 0.12, p[1] * 0.12, -1]);
};
const earK = (p) => { const a = abs(p[0]), t = earAt(a, p[1], p[2])[2]; return step(-0.2, 1.4, t) * step(1.0, 0.2, ear(a, p[1], p[2])); };
const headW = (p) => { const e = earK(p), n = step(10.6, 9.6, p[2]) * step(2.4, 1.6, hypot(p[0], p[1])); return [['ear' + side(p), e], ['neck', n * (1 - e)], ['head', (1 - n) * (1 - e)]]; };
const headFlow = (p) => (earK(p) > 0.5 ? (p[0] < 0 ? flip(earT) : earT) : nearest(p, CHEEKS.concat(CREST, NAPE), 0.35) ?? norm(add(sub(p, [0, 7, 12]), [0, -2, 0])));

// ---------------------------------------------------------------- части

const M = { HEAD: 0, BODY: 1, PAW: 2, FOOT: 3, WING: 4, SNOUT: 5, TONGUE: 6 };
const PARTS = [
  { name: 'голова', mat: M.HEAD, head: true, sdf: head, lo: [-6.8, -5.6, 7.9], hi: [6.8, 6.0, 22.8], cell: 0.16, bones: headW, flow: headFlow, aux: (p) => [clamp(skull(...p), -2, 2), 0] },
  { name: 'пятачок', mat: M.SNOUT, head: true, sdf: nose, lo: [-1.3, 4.7, 11.1], hi: [1.3, 6.4, 13.5], cell: 0.11, bones: only('head') },
  { name: 'глаза', mat: MAT.EYE, head: true, sdf: eyes, lo: [-3.3, 1.0, 11.5], hi: [3.3, 4.1, 14.6], cell: 0.24, bones: only('head') },
  { name: 'клыки', mat: MAT.TEETH, head: true, tiny: true, sdf: (x, y, z) => tufts(x, y, z, FANGS, 1e9, 0.01), lo: [-3.2, 2, 8.8], hi: [3.2, 6, 12.6], cell: 0.09, bones: only('head') },
  { name: 'язык', mat: M.TONGUE, head: true, tiny: true, sdf: (x, y, z) => egg(x, y, z, 0, 3.7, 9.75, 0.95, 1.3, 0.48), lo: [-1.2, 2.2, 9], hi: [1.2, 5.2, 10.5], cell: 0.12, bones: only('head') },
  { name: 'паутина', mat: MAT.WHISKER, head: true, thin: true, tiny: true, ink: false, mesh: () => hairs(WEB, 0.04), bones: only('earL') },
  { name: 'тело', mat: M.BODY, sdf: body, lo: [-6.6, -3.2, 0.7], hi: [6.6, 3.6, 11], cell: 0.17, bones: bodyW, flow: bodyFlow, aux: (p) => { const q = [abs(p[0]), p[1], p[2]]; return [max(armK(q), legK(q)), nearest(p, RUFF, 0.12) ? 1 : 0]; } },
  { name: 'крыло', mat: M.WING, sdf: wing, lo: [0.3, -4.2, 1.8], hi: [12.5, -0.8, 13.7], cell: 0.13, bones: wingW, twin: true, aux: (p) => [min(bones_(...p) + 0.17, 5), -rim(p[0], p[2])] },
  { name: 'кисть', mat: M.PAW, sdf: HAND.sdf, lo: [4.2, -2.0, 1.0], hi: [8.8, 3.0, 6], cell: 0.125, bones: HAND.bones, twin: true, flow: () => F, aux: HAND.local },
  { name: 'ступня', mat: M.FOOT, sdf: FEET.sdf, lo: [0.2, -2, -0.3], hi: [3.8, 3.8, 2.7], cell: 0.13, bones: FEET.bones, twin: true, flow: () => [0, 1, 0] },
  { name: 'когти', mat: MAT.CLAW, tiny: true, sdf: (x, y, z) => tufts(x, y, z, CLAWS, 1e9, 0.01), lo: [0.4, -1.8, 0], hi: [9, 4.6, 4.6], cell: 0.085, bones: (p) => (p[2] < 1 && p[1] > 1.6 && p[0] < 3.4 ? [['toeR', 1]] : HAND.bones(p)), twin: true },
  { name: 'крюк', mat: MAT.CLAW, tiny: true, sdf: (x, y, z) => tufts(x, y, z, HOOK, 1e9, 0.01), lo: [5.6, -3.6, 12.4], hi: [7.5, -1.4, 15.2], cell: 0.09, bones: only('wbR'), twin: true },
  ...PISTOL,
];

// ---------------------------------------------------------------- краска

const v3 = (p) => `vec3(${p.map((c) => c.toFixed(3))})`, n3 = (c) => c.toFixed(3);
const glsl = {
  common: `
const vec3 EYE=${v3(EYE)};
float around(vec3 p){return atan(abs(p.x),max(p.y-${n3(JAW)},.05));}
float grin(vec3 p){float a=around(p);return p.z-10.3-1.05*a*a;}
float lip(vec3 p){float a=around(p)/${n3(GRIN)};return abs(grin(p))-(a>1.?-1.:.72*pow(max(1.-a*a,0.),.6)-.02);}
float slit(vec3 p){float ex=abs(p.x)-EYE.x,ez=p.z-EYE.z;return max(max(ez-.3-.5*ex,-ez-.86+.08*ex),max(max(ex-1.42+.24*(ez-.45)*(ez-.45),length(vec3(ex,p.y-EYE.y,ez))-1.85),EYE.y-p.y));}
vec3 earAt(vec3 p){vec3 r=vec3(abs(p.x),p.yz)-${v3(EAR)};return vec3(dot(r,${v3(earS)}),dot(r,${v3(earN)}),dot(r,${v3(earT)}));}
float earW(vec3 e){return (e.x<0.?2.9:1.95)*pow(sin(PI*clamp(.2+.8*e.z/${n3(earLen)},0.,1.)),.95);}
`,
  furry: [0, 1],
  pen: `float pen(vec3 r,int m,float w){if(m==2)w*=.85;if(m==4)w*=.85;
 if(m==0){if(r.y>2.)w=mix(-.12,w,ss(.12,.55,slit(r)));if(r.y>1.6&&r.z<12.4&&around(r)<1.2)w*=ss(.2,.7,lip(r));}
 return w;}`,
  paint: `
void head(){
 vec3 p=q,e=earAt(q);float x=abs(p.x),w=earW(e),near=length(vec3(x,p.yz)-EYE);
 bool ear=e.z>.6&&p.z>15.&&abs(e.x)<w+.3;
 coat(12.,5.);
 c=mix(C(0x805d4b),C(0x64473b),ss(13.,16.,p.z+(h-.5)));c=mix(c,C(0x49332d),ss(1.4,2.1,atan(x,p.y+1.)+(h-.5)*.4)*.6);
 if(ear){
  // чаша уха: розовая, кант шерстью, жилки вдоль и три складки поперёк
  float front=e.y-(.17*e.x*e.x-.25),in_=cut(w-.3-abs(e.x)-(h-.5)*.18)*ss(-.02,.06,front)*ss(.9,1.8,e.z+(h-.5))*(1.-ss(.42,.5,front)*ss(.35,.5,abs(e.x+.2)));
  vec3 k=mix(C(0xd98a88),C(0xb8626e),ss(.25,.8,noise(vec3(e.x*1.6,e.z*.5,1.))));k=mix(k,C(0x7c3f50),ss(3.4,.8,e.z)*.85);k=mix(k,C(0xe5a49a),ss(.75,.2,abs(e.x+.5)/w)*ss(3.,5.,e.z)*.5);
  float u=e.x/w,v=fract(u*4.5+.12*sin(e.z*1.3))-.5;k=mix(k,C(0x8d4657),line(v,.05)*ss(1.,3.,e.z)*step(.4,noise(vec3(u*9.,e.z*.7,4.)))*.7);
  float t=0.;for(int i=0;i<3;i++){float z0=3.1+float(i)*1.05;t=max(t,line(e.z-z0-.9*(u+.8)*(u+.8)*.8,.075*ss(.05,-.55,u))*step(-.82,u)*step(u,.05));}
  c=mix(c,k,in_);ink=max(ink,t*in_);if(in_>.5){fur=false;h=.5;soft=0.;gloss=.12;}else strands();
  rimK=.8;fold=vec2(.2,.5);return;}
 // лицо светлее, вокруг глаз тень, морда почти голая
 float m=ss(3.2,1.6,length((p-vec3(0.,5.,11.))*vec3(.8,.8,1.))+(h-.5)*.6);c=mix(c,C(0xa57f67),m);
 c=mix(c,C(0x3b2a28),ss(2.25,1.75,near+(h-.5)*.25)*step(p.y,9.));
 strands();
 // сквозь ноздри видно не морду, а темноту
 c=mix(INK,c,cut(length((vec3(x,p.yz)-vec3(.4,5.6,12.1))*vec3(1.,.4,.68))-.36));
 if(p.y>2.)ink=max(ink,1.-ss(.09,.15,slit(p)));
 // пасть: чем глубже, тем темнее; губа обведена
 if(p.y>1.4&&p.z<12.6){float l=lip(p);
  if(l<.02&&aux.x<-.12){c=mix(C(0x7a2230),C(0x1d1016),ss(-.25,-.9,aux.x));fur=false;h=.5;rimK=0.;}
  ink=max(ink,line(l-.03,.06)*step(around(p),${n3(GRIN)}+.06));
  if(aux.x>-.12)rimK=ss(.05,.5,l);}
 rimK*=ss(1.7,2.4,near);rimT=.1;fold=vec2(.2,.46);foldH=0.;}
void wing(){
 vec3 p=vec3(abs(q.x),q.yz);vec2 r=vec2(p.x-${n3(WW[0])},${n3(WW[2])}-p.z);float a=atan(r.x,r.y),l=length(r),s=aux.x,e=aux.y;
 c=mix(C(0xb47a92),C(0x8f5a78),ss(.3,.72,noise(q*.55+2.)));c=mix(c,C(0xc9929f),ss(.55,.75,noise(q*.9+7.))*.4);
 c=mix(c,C(0x5e3a55),ss(1.1,.2,s)*.7);
 // жилки веером от запястья и поперечные, рвутся шумом
 float g=a*7.+.3*noise(q*.5),v=line(fract(g)-.5,.035)*ss(1.5,3.,l);
 float t=line(fract(l*.42+.3*abs(sin(g*3.1416)))-.5,.02)*step(.46,noise(q*.9+4.))*ss(.3,.7,s);
 c=mix(c,C(0x67405c),max(v,t*.8)*.75);
 // край темнее, спицы бурые
 c=mix(c,C(0x54344c),ss(.3,.12,e)*.8);
 float k=cut(.2-s);c=mix(c,mix(C(0x5b4047),C(0x44303a),n1),k);ink=max(ink,line(s-.21,.028)*.8);
 soft=.04;gloss=.05;ridge=1.;fold=vec2(.14,.4);rimK=.8;}
bool paint(){
 if(mat==0)head();
 else if(mat==1){coat(11.,4.5);float x=abs(q.x);
  c=mix(C(0x7a594a),C(0x64483c),ss(.4,.7,n1));
  // пузо и бока тёмные, ворот светлый
  c=mix(c,C(0x33262a),cut(.45-aux.x-(h-.5)*.4)*(1.-aux.y)*ss(9.,8.6,q.z));
  c=mix(c,mix(C(0xa07a62),C(0x7a594a),ss(7.4,9.6,q.z)),aux.y);
  strands();fold=vec2(.2,.46);foldH=0.;rimT=.05;}
 else if(mat==2){coat(12.,5.);soft=.3;c=mix(mix(C(0x7a594a),C(0x64483c),ss(.4,.7,n1)),C(0x8a6656),ss(1.4,3.,aux.x+(h-.5)*.4));strands();
  c=mix(c*mix(.8,1.1,ss(.2,.8,h)),C(0xb0707a),cut(aux.y-.48+.12*n1)*ss(.2,.4,aux.x));fold=vec2(.1,.26);foldH=0.;}
 else if(mat==3){coat(12.,5.);soft=.3;c=mix(C(0x6b4e41),C(0x8a6656),ss(.4,2.4,q.y))*mix(.8,1.1,ss(.2,.8,h));c=mix(c,C(0x4a3437),ss(.12,.04,q.z));}
 else if(mat==4)wing();
 else if(mat==5){c=mix(C(0xa9746c),C(0x7f554f),ss(12.,12.9,q.z));gloss=.5;soft=.3;float d=length((vec3(abs(q.x),q.yz)-vec3(.4,5.95,12.1))*vec3(1.,.5,.68));float k=1.-cut(d-.24);c=mix(c,INK,k);gloss*=1.-k;ridge*=1.-k;}
 else if(mat==6){c=mix(C(0xd9604f),C(0xb03c40),ss(4.6,3.2,q.y));ink=line(q.x,.045)*step(q.y,4.7)*.8;gloss=.5;rimK=0.;}
 else if(mat==20){eye(EYE,.3+.5*(abs(q.x)-EYE.x),-1.05-.08*(abs(q.x)-EYE.x),.46,.21,C(0xffa52e),C(0xc93a14),C(0x5a4037));c=mix(c,INK,1.-ss(.07,.13,-slit(q)));}
 else return false;
 return true;}`,
};

export default {
  key: 'mysh', name: 'Висяк', alt: 'Летучая мышь Висяк', rig, parts: PARTS, glsl,
  page: {
    mid: 9.6, face: 13.2, eye: [0, 0.35, 2.4],
    pace: { walk: { cycle: 0.98, reach: 3.6, stance: 0.6 }, run: { cycle: 0.62, reach: 4.6, stance: 0.3 }, sneak: { cycle: 1.3, reach: 3.0, stance: 0.62 } },
    /// Хвоста нет, его числа в позе держат крылья: tp — взмах вверх, tu — сложено (1) или раскрыто, tc — вперёд, tw — дрожь.
    moves: {
      idle(t) {
        const p = idle(t), k = (t * 0.115) % 1, open = step(0.55, 0.63, k) * step(0.92, 0.82, k), b = sin(t * 2.3);
        return { ...p, tu: mix(0.3 + 0.05 * b, -0.05, open), tp: mix(0.03 * b - 0.06, 0.34 + 0.12 * sin(t * 13), open), tc: mix(0.12, -0.05, open), tw: 0.4, gp: p.gp + 0.1 * open, hz: p.hz + 0.25 * open };
      },
      walk(ph) { const p = walk(ph), a = ph * TAU; return { ...p, tu: 0.55 + 0.08 * cos(2 * a), tp: 0.05 - 0.1 * cos(2 * a - 0.9), tc: 0.05, tw: 0.5 }; },
      /// Низкий подлёт: взмах — вверх, ноги волочатся и загребают.
      run(ph) {
        const a = ph * TAU * 2, c = cos(a), s = sin(a), o = { hz: -0.2, up: 2.3 - 0.75 * sin(a + 0.4), hp: -0.72 + 0.05 * s, sp: -0.2, gp: 0.0 + 0.05 * c, hr: 0.05 * sin(ph * TAU), er: 0.55 + 0.1 * c, tp: -0.2 + 0.08 * c, tu: 0.08 + 0.3 * max(s, 0), tc: -0.2 - 0.46 * c, tw: 0, sq: 1 };
        for (const [k, d] of [['R', 0], ['L', 0.5]]) {
          const u = (ph + d) * TAU, w = cos(u), z = sin(u);
          Object.assign(o, { ['F' + k + 'x']: 1.7, ['F' + k + 'y']: -2.4 + 1.5 * w, ['F' + k + 'z']: 0.9 + 0.8 * z, ['F' + k + 'a']: -1.15 + 0.35 * w, ['F' + k + 'w']: 0.1, ['F' + k + 'k']: 0.3, ['A' + k + 'x']: 1.6 + 0.2 * w, ['A' + k + 'y']: 1.5 - 1.1 * w, ['A' + k + 'z']: -2.3 - 0.4 * w, ['p' + k + 'y']: -1, ['c' + k]: 0.45 });
        }
        return pose(o);
      },
      crouch(t, ph, move) { return { ...crouch(t, ph, move), tu: 0.62, tp: -0.12 + 0.03 * sin(t * 2.6), tc: 0.02, tw: 0.4 }; },
    },
    /// Его глазами крылья разведены вперёд: перепонка видна по краям кадра.
    own(q, p, g) { q.tc = mix(1.25, 0.8, g) + (p.tc - 0.1) * 0.12; q.tu = 0; q.tp = p.tp * 0.3 + 0.08; return q; },
    drive(put, { Q, B, p, d, actor }) {
      const air = step(0.5, 4, p.up) * (1 - actor.fast), v = clamp((d.hv?.[2] ?? 0) * 0.012, -0.35, 0.45);
      const fold = clamp(p.tu * (1 - air), -0.1, 1), shiver = sin(d.t * 17) * 0.02 * p.tw, cup = max(p.tc - 0.4, 0); // cup — крыло обнимает, а не торчит
      for (const s of 'RL') {
        const m = s === 'R' ? 1 : -1, y = (a) => turn([0, 1, 0], m * a), z = (a) => turn([0, 0, 1], m * a), lift = p.tp * 1.35 - v * (1 - actor.fast * 0.8);
        put(B['wa' + s], qmul(Q[B.chest], qmul(z(p.tc - fold * 0.12 - cup * 0.95), y(0.35 * fold - lift * 0.75))));
        put(B['wb' + s], qmul(Q[B['wa' + s]], qmul(z(cup * 0.95 - 0.12 * fold), y(-0.55 * fold - lift * 0.35 + shiver))));
        const Qb = Q[B['wb' + s]];
        put(B['wc' + s], qmul(Qb, qmul(z(cup * 0.45 - lift * 0.12), y(1.22 * fold + lift * 0.16 + shiver))));
        put(B['wd' + s], qmul(Qb, qmul(z(cup * 0.35 - lift * 0.2), y(0.84 * fold + lift * 0.12 - shiver))));
        put(B['we' + s], qmul(Qb, qmul(z(cup * 0.2 - lift * 0.2), y(0.42 * fold + lift * 0.08))));
      }
    },
  },
};
