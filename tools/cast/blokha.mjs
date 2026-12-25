// Блоха — дворняга: лохмы во все стороны, уши разной длины, язык наружу, красный ошейник с пряжкой, репей на боку.
import { min, max, abs, hypot, sin, cos, exp, atan2, PI, clamp, mix, step, add, sub, dot, cross, norm, melt, carve, armpit, egg, cone, tuft, tufts, shag as thatch, blade, box, flip, side, only, bend, chain, along, curve, SPIKE, skeleton, paws, feet, tails, PISTOL, MAT } from './kit.mjs';
import { tipOf } from "./krysa.mjs";

// ---------------------------------------------------------------- суставы

const NECK = [0, 0.1, 10.9];
const SHOULDER = [2.3, 0, 8.7], ELBOW = [4.5, -0.35, 6.9], WRIST = [6.2, 0.25, 5.1];
const HIP = [1.4, 0, 5.4], KNEE = [1.75, 0.5, 3.2], ANKLE = [1.95, -0.15, 1.05], BALL = [1.95, 1.6, 0.48];
const TAIL = [[0, -1.8, 5.8], [0, -3.4, 5.9], [0, -4.8, 6.8], [0, -5.7, 8.3], [0, -6.0, 10.1], [0, -5.5, 11.9]];
/// Уши: излом у макушки, дальше висят; правое длиннее. `p` — середина, `w` — полуширина.
const EARS = [
  { s: 1, p: [[2.6, -0.5, 17.0], [4.2, -0.3, 18.0], [5.5, 0.0, 17.2], [6.2, 0.3, 15.3], [6.3, 0.5, 13.3]], w: [1.0, 1.1, 1.5, 1.85, 1.3] },
  { s: -1, p: [[-2.6, -0.5, 17.0], [-4.1, -0.3, 18.2], [-5.4, 0.1, 17.7], [-6.2, 0.5, 16.2], [-6.4, 0.7, 14.8]], w: [1.0, 1.1, 1.45, 1.7, 1.15] },
].map((e) => ({ ...e, u: norm([-0.5 * e.s, 0.87, 0]) }));
const TONGUE = [[0, 3.8, 11.6], [0, 5.5, 11.75], [0.03, 6.8, 11.6], [0.14, 7.55, 10.75], [0.28, 7.6, 9.3]];
const TAG = [[0.55, 2.95, 8.95], [0.6, 3.05, 8.35], [0.6, 3.05, 7.8]];
const HAND = paws({ elbow: ELBOW, wrist: WRIST, size: 1.1, wide: 1.06 }), FEET = feet({ ankle: ANKLE, ball: BALL, size: 1.14 }), TAILS = tails(TAIL);
const { F } = HAND;
const rig = skeleton({
  at: { hips: [0, 0, 5.6], spine: [0, 0, 6.6], chest: [0, 0, 7.9], neck: [0, 0, 9.7], head: NECK, ear: [2.6, -0.5, 17], shoulder: SHOULDER, elbow: ELBOW, wrist: WRIST, hip: HIP, knee: KNEE, ankle: ANKLE, ball: BALL },
  hand: HAND, tail: TAIL, legs: { low: 1.4, high: 5.4, lift: 0.7 }, heel: [1.95, -1.7, 0],
  dangles: [...EARS.map((e) => ({ parent: 'head', pts: [e.p[1], e.p[3], e.p[4]] })), { parent: 'head', pts: [TONGUE[2], TONGUE[3], TONGUE[4]] }, { parent: 'neck', pts: TAG }],
});

// ---------------------------------------------------------------- лохмы

const rnd = (i) => { const s = sin(i * 127.1 + 3.7) * 43758.5; return s - Math.floor(s); };
/// Вихор: главный острый клок и два-три тонких вразнобой.
const mop = (a, b, c, r, seed = a[0] * 7 + a[2] * 3 + a[1]) => {
  const d = norm(sub(c, a)), u = norm(cross(d, abs(d[2]) < 0.8 ? [0, 0, 1] : [0, 1, 0])), v = cross(d, u), l = hypot(...sub(c, a));
  const o = (x, y, z) => add(add(add([0, 0, 0], u, x), v, y), d, z), out = [tuft(a, b, c, r, 0.09, SPIKE)];
  [-1, 1].forEach((k, i) => { const j = rnd(seed + i), g = rnd(seed * 3 + i + 9); out.push(tuft(add(a, o((g - 0.5) * r, k * 0.7 * r, 0)), add(b, o((g - 0.3) * r, k * (1.0 + j * 0.5) * r, -0.08 * l)), add(c, o((g - 0.2) * r * 1.6, k * (1.3 + j) * r, -(0.12 + 0.36 * j) * l)), r * (0.5 + 0.25 * g), 0.08, SPIKE)); });
  return out;
};
const both = (list) => list.flatMap((s, i) => [...mop(...s), ...mop(...s.slice(0, 3).map((p, k) => add(flip(p), [rnd(i + k) - 0.5, rnd(i * 3 + k) - 0.5, rnd(i * 5 + k) - 0.5], k * 0.3)), s[3], i * 11 + 5)]);
/// Клок с поверхности `base`: из `o` наружу по `dir`, дальше ложится по `flow`.
const shag = (base, o, dir, flow, len, r, lift = 0.5) => {
  dir = norm(dir); flow = norm(flow);
  let h = 0;
  while (h < 6 && base(...add(o, dir, h)) < 0) h += 0.05;
  const a = add(o, dir, h - r * 0.75);
  return tuft(a, add(add(a, dir, r * 0.75 + lift * 0.7), flow, len * 0.5), add(add(a, dir, r * 0.75 + lift), flow, len), r, 0.06, SPIKE);
};
const nearest = (list, p, near, v) => { for (const s of list) { if (hypot(...sub(p, s.mid)) - s.far > near) continue; for (let i = 0; i < 4; i++) { const d = cone(...p, s.p[i], s.p[i + 1], s.w[i], s.w[i + 1]); if (d < near) { near = d; v = norm(sub(s.p[i + 1], s.p[i])); } } } return v; };

// ---------------------------------------------------------------- голова

const EYE = [1.72, 2.85, 15.0], EYE_R = 1.52;
/// Пасть — по углу вокруг морды: сверху улыбка, челюсть отвисла.
const MOUTH = [12.2, 0.1, 0.8], WIDE = 1.24, GAPE = 1.3, JAW = 2.6;
const round = (x, y) => atan2(x, max(y - JAW, 0.05));
const lipTop = (a) => MOUTH[0] + MOUTH[1] * a + MOUTH[2] * a * a, gap = (a) => GAPE * max(1 - (a / WIDE) ** 2, 0) ** 0.75;
const lip = (x, y, z) => { const a = round(x, y), u = lipTop(a) - z; return max(-u, u - gap(a)) - 0.02 + max(abs(a) - WIDE, 0) * 1.5; };
/// Разрез глаза: весёлый, верхнее веко чуть нахальное.
const slit = (ex, ez) => max(ez - 0.68 - 0.24 * ex + 0.24 * ex * ex, -ez - 0.98 - 0.04 * ex + 0.33 * ex * ex, abs(ex + 0.05) - 1.4 + 0.35 * ez * ez);
const skull = (x, y, z) => {
  const a = abs(x);
  let d = egg(x, y, z, 0, -0.2, 14.7, 4.1, 3.8, 3.5);
  d = melt(d, egg(a, y, z, 2.3, 1.1, 13.2, 2.1, 2.3, 2.0), 1.3);
  // морда широкая, тупая; щёки-брыли по бокам носа
  d = melt(d, cone(a * 0.93, y, z, [0, 3.0, 13.2], [0, 6.3, 13.25], 2.25, 1.5), 1.1);
  d = melt(d, egg(a, y, z, 0.95, 6.6, 13.0, 1.1, 1.35, 0.92), 0.5);
  d = melt(d, cone(x, y, z, [0, 3.2, 14.7], [0, 7.2, 14.1], 0.95, 0.8), 0.8);
  d = melt(d, cone(a * 0.92, y, z, [0, 2.4, 11.9], [0, 5.55, 11.0], 1.8, 1.08), 0.6);
  d = melt(d, hypot(a - EYE[0], y - EYE[1], z - EYE[2]) - EYE_R - 0.2, 0.4);
  return melt(d, cone(a, y, z, [0.55, 4.05, 16.15], [3.0, 2.6, 16.65], 0.4, 0.25), 0.5);
};
const HAIR = both([
  // щёки и загривок
  [[3.5, 0.9, 14.8], [5.0, 0.1, 14.4], [6.0, -1.2, 13.5], 0.75],
  [[3.5, 1.4, 13.6], [5.1, 1.0, 12.8], [6.1, 0.0, 11.6], 0.85],
  [[3.3, 2.0, 12.6], [4.6, 1.9, 11.5], [5.2, 1.2, 10.1], 0.8],
  [[2.6, 2.9, 11.9], [3.5, 3.2, 10.8], [3.7, 2.8, 9.7], 0.68],
  // борода
  [[1.3, 4.9, 10.8], [1.75, 5.4, 9.8], [2.0, 5.1, 8.8], 0.6],
]).concat(mop([0, 5.4, 10.7], [-0.15, 6.0, 9.7], [-0.1, 5.7, 8.7], 0.62));
/// Затылок: пряди черепицей от макушки к шее.
const NAPE = thatch(skull, { mid: [0, -0.2, 14.4], from: 0.35, to: 2.65, lift: 0.7, len: 3.0, r: 0.72, gap: 1.45, seed: 2, keep: (p) => p[1] < 0.3 });
/// Одна крупная прядь; `pair` — и зеркальная ей.
const lock = (a, b, c, r) => tuft(a, b, c, r, 0.09, SPIKE), pair = (list) => list.flatMap((s) => [lock(...s), lock(...s.slice(0, 3).map(flip), s[3])]);
/// Усы — три толстые пряди с брылей назад вдоль верхней губы: пасть под ними чистая.
const STACHE = pair([
  [[0.8, 7.35, 12.95], [1.8, 7.35, 12.85], [2.65, 6.75, 12.3], 0.5],
  [[1.45, 6.4, 13.25], [2.5, 6.05, 13.3], [3.3, 5.3, 12.85], 0.54],
  [[1.75, 5.2, 13.75], [2.8, 4.75, 13.9], [3.75, 3.8, 13.6], 0.48],
]);
/// Брови — три пряди веером вверх и наружу, над глазом.
const BROWS = pair([
  [[0.4, 4.0, 16.25], [1.2, 4.45, 16.95], [2.1, 4.25, 17.8], 0.58],
  [[1.3, 3.65, 16.5], [2.4, 3.8, 17.1], [3.5, 3.2, 17.65], 0.62],
  [[2.3, 3.05, 16.55], [3.4, 2.85, 16.9], [4.6, 1.9, 17.0], 0.54],
]);
const FRINGE = [
  [[0.1, 2.3, 17.1], [0.75, 4.0, 18.2], [1.7, 5.4, 18.0], 0.86], [[-0.8, 2.0, 17.1], [-1.6, 3.2, 18.5], [-2.9, 4.0, 18.8], 0.76],
  [[1.1, 1.3, 17.2], [2.2, 1.9, 18.6], [3.6, 2.0, 19.1], 0.76], [[-0.2, 1.1, 17.4], [-0.6, 1.7, 19.2], [-1.7, 2.1, 20.4], 0.84],
  [[0.6, 0.0, 17.5], [1.2, -0.3, 19.2], [2.4, -0.9, 20.1], 0.8], [[-1.0, -0.5, 17.3], [-1.9, -1.3, 18.7], [-3.1, -2.4, 19.1], 0.76],
  [[0.1, -1.4, 17.4], [0.2, -3.0, 18.6], [0.6, -4.7, 18.6], 0.82],
  // между крупными — помельче, чтобы у корня не было залысин
  [[-0.3, 2.6, 17.0], [-0.5, 4.0, 17.9], [-0.9, 5.1, 17.7], 0.62], [[0.9, 2.1, 17.0], [1.7, 3.3, 18.0], [2.9, 4.0, 18.1], 0.62], [[0.4, 1.4, 17.4], [0.7, 1.9, 18.8], [0.9, 2.1, 20.0], 0.62],
  [[-1.4, 1.2, 17.0], [-2.5, 1.7, 18.0], [-3.7, 1.8, 18.2], 0.62], [[-0.4, 0.1, 17.5], [-0.8, -0.2, 18.9], [-1.0, -0.9, 20.0], 0.64], [[1.4, 0.3, 17.1], [2.5, 0.0, 18.0], [3.7, -0.7, 18.3], 0.62],
  [[1.0, -1.2, 17.2], [1.8, -2.4, 18.0], [2.5, -3.8, 18.0], 0.62], [[-0.7, -1.7, 17.1], [-1.2, -3.1, 17.9], [-1.8, -4.4, 17.7], 0.62],
].map((s) => lock(...s));
/// Светлые клоки чёлки, остальные карамельные.
const LIGHT = [0, 3, 8, 11].map((i) => FRINGE[i]);
const headIn = (x, y, z) => {
  let d = skull(x, y, z);
  const a = abs(x), ex = a - EYE[0], ez = z - EYE[2], ball = hypot(ex, y - EYE[1], ez);
  d = carve(d, max(slit(ex, ez), ball - EYE_R - 0.65, EYE[1] + 0.25 - y), 0.1);
  if (y > 2 && z < 15 && a < 3.9 && d > -3 && d < 1) d = carve(d, max(lip(x, y, z), -1.7 - d, 2.7 - y), 0.1);
  d = melt(d, cone(x, y, z, [0, 0, 9.4], [0, 0.1, 11.8], 1.75, 2.1), 0.5);
  d = tufts(x, y, z, HAIR, d, 0.34);
  d = tufts(x, y, z, NAPE, d, 0.22);
  d = tufts(x, y, z, FRINGE, d, 0.3);
  d = tufts(x, y, z, STACHE, d, 0.26);
  d = tufts(x, y, z, BROWS, d, 0.34);
  return d; // полости под яблоко нет: кожа вышла бы тоньше ячейки и дырявой, хватает разреза
};
const teeth = (x, y, z) => {
  const d = skull(x, y, z), a = round(x, y), u = lipTop(a) - z, g = gap(a);
  // отдельные треугольные зубы: [где, полуширина, длина], самый длинный — клык
  const row = (list) => max(...list.map(([c, w, h]) => h * max(1 - abs(abs(a) - c) / w, 0)));
  const up = min(row([[0.12, 0.1, 0.34], [0.34, 0.09, 0.38], [0.58, 0.11, 0.82], [0.8, 0.08, 0.46], [0.96, 0.06, 0.32]]), g * 0.75), low = min(row([[0.44, 0.1, 0.52], [0.7, 0.08, 0.36]]), g * 0.5);
  return max(d + 0.2, -d - 0.5, abs(a) - WIDE + 0.16, min(max((u - up + 0.1) * 0.6, -u - 0.3, abs(a) - 1.02), max((g - u - low + 0.1) * 0.6, u - g - 0.3, abs(a) - 0.8)));
};
const nose = (x, y, z) => {
  const d = melt(egg(x, y, z, 0, 7.9, 14.15, 1.14, 0.86, 0.75), egg(x, y, z, 0, 8.1, 13.6, 0.5, 0.6, 0.55), 0.5);
  return carve(d, egg(abs(x), y, z, 0.56, 8.72, 13.92, 0.24, 0.32, 0.17), 0.1);
};
/// Яблоко — только под разрезом: целый шар просвечивал сквозь тонкую кожу чёрными крапинами.
const eyes = (x, y, z) => { const ex = abs(x) - EYE[0], ez = z - EYE[2]; return max(hypot(ex, y - EYE[1], ez) - EYE_R, slit(ex, ez) - 0.22, EYE[1] - 0.4 - y); };
/// Язык: сплющенная лента через губу; живёт на своих костях.
const FLAT = 0.3, LOLL = Array.from({ length: 17 }, (_, i) => { const t = i / 4, [x, y, z] = curve(TONGUE, t); return { p: [x * FLAT, y, z], r: t < 2.9 ? 0.29 + 0.012 * t : 0.325 * Math.sqrt(max(1 - ((t - 2.9) / 1.13) ** 2, 0.02)) }; });
const tongue = (x, y, z) => { let d = 1e9; for (let i = 0; i < 16; i++) d = min(d, cone(x * FLAT, y, z, LOLL[i].p, LOLL[i + 1].p, LOLL[i].r, LOLL[i + 1].r)); return d + 0.09 * exp(-(((x - 0.05) / 0.17) ** 2)) * step(5, 6, y); };

for (const e of EARS) {
  const [, , , d, t] = e.p, at = (k, z) => add(add(t, e.u, k * e.w[4]), [0, 0, z]), n = [e.s * 0.87, 0.5, 0];
  // низ и край — рваные
  e.t = [[-0.9, 0.5, 1.2, 0.42], [-0.35, 0.3, 2.0, 0.5], [0.25, 0.3, 1.4, 0.46], [0.8, 0.5, 1.7, 0.42]].map(([k, z, l, r]) => tuft(at(k * 0.75, z + 0.4), at(k, z - l * 0.5), add(at(k * 1.25, z - l), n, 0.1), r, 0.02, SPIKE))
    .concat([0, 1, 2].map((i) => { const c = mix(0.15, 0.85, i / 2), p = add(add(d, sub(t, d), c), e.u, -1.55 + 0.25 * i); return tuft(p, add(add(p, e.u, -0.35), [0, 0, -0.5]), add(add(p, e.u, -0.75), [0, 0, -1.2 - 0.3 * i]), 0.4, 0.02, SPIKE); }));
}
const ear = (x, y, z, e) => {
  // края свисают ниже середины, поэтому излом круглый
  const s = clamp((x - e.p[2][0]) * e.u[0] + (y - e.p[2][1]) * e.u[1], -2, 2);
  z += 0.2 * s * s * step(14.5, 17, z);
  let d = 1e9;
  for (let i = 0; i < 4; i++) d = melt(d, blade(x, y, z, e.p[i], e.p[i + 1], e.u, e.w[i], e.w[i + 1], 0.32), 0.3);
  return tufts(x, y, z, e.t, d, 0.25);
};
const ears = (x, y, z) => ear(x, y, z, EARS[x > 0 ? 0 : 1]);

// ---------------------------------------------------------------- тело: одна шкура от шеи до щиколоток

const ARM = [SHOULDER, ELBOW, WRIST], LEG = [HIP, KNEE, ANKLE];
const torso = (x, y, z) => melt(melt(egg(x, y, z, 0, 0.1, 6.7, 2.65, 2.3, 2.2), egg(x, y, z, 0, 0.15, 8.6, 2.5, 2.05, 1.5), 1.2), cone(x, y, z, [0, 0.1, 9], [0, 0.1, 10.2], 1.85, 1.75), 0.7);
const arm = (x, y, z) => melt(cone(x, y, z, SHOULDER, ELBOW, 1.32, 1.02), cone(x, y, z, ELBOW, add(WRIST, F, -0.1), 1.02, 0.92), 0.2);
const leg = (x, y, z) => melt(cone(x, y, z, HIP, KNEE, 1.85, 1.22), cone(x, y, z, KNEE, [1.95, -0.15, 1.4], 1.2, 0.98), 0.4);
const bare = (x, y, z) => { const a = abs(x); return melt(melt(torso(x, y, z), arm(a, y, z), 0.7), melt(leg(x, y, z), leg(-x, y, z), 0.5), 0.6); };
const COAT = [];
{
  let n = 0;
  const j = (k = 1) => (rnd(++n) - 0.5) * 2 * k;
  // грудь и живот — длинные, спина и бока — короче
  [9.0, 8.0, 7.0, 6.0].forEach((z, row) => { for (let i = 0; i < 14; i++) { const f = (i + (row % 2) * 0.5) / 14 * 2 * PI - PI + j(0.12), front = step(1.5, 0.5, abs(f)); if (abs(abs(f) - PI / 2) < 0.5 && z > 7.5) continue; COAT.push(shag(torso, [0, 0, z], [sin(f), cos(f), 0], [sin(f) * 0.3 + j(0.2), 0.05 - 0.2 * (1 - front), -1], mix(1.15, row > 1 ? 1.15 : 1.75, front) + j(0.4), mix(0.46, 0.52, front) + j(0.12), 0.42)); } });
  for (const s of [1, -1]) {
    const m = (p) => [p[0] * s, p[1], p[2]], base = (x, y, z) => bare(x, y, z);
    const ring = (a, b, t, count, len, r, down, from = 0) => {
      const d = norm(sub(b, a)), u = norm(cross(d, [0, 1, 0])), v = cross(d, u), o = add(a, sub(b, a), t);
      for (let i = 0; i < count; i++) { const f = from + (i + j(0.2)) / count * 2 * PI, dir = add([0, 0, 0].map((_, c) => u[c] * cos(f)), v, sin(f)); if (a === SHOULDER ? t < 0.6 && dir[0] + dir[2] < 0 : a !== ELBOW && dir[0] < -0.2) continue; COAT.push(shag(base, m(o), m(dir), m(add(d, [0, 0, -1], down)), len * (1 + j(0.4)), r * (1 + j(0.25)), 0.35)); }
    };
    // плечо, локоть с бахромой, пушистая манжета над кистью
    ring(SHOULDER, ELBOW, 0.05, 6, 1.5, 0.5, 0.4); ring(SHOULDER, ELBOW, 0.55, 6, 1.35, 0.44, 0.5); ring(SHOULDER, ELBOW, 1.0, 6, 1.4, 0.42, 0.5);
    ring(ELBOW, WRIST, 0.45, 6, 1.35, 0.4, 0.35); ring(ELBOW, WRIST, 0.85, 8, 1.2, 0.4, 0.1, 0.3);
    // бёдра, колени, лохмы над ступнёй
    ring(HIP, KNEE, 0.25, 7, 1.6, 0.5, 0.2); ring(HIP, KNEE, 0.85, 8, 1.4, 0.46, 0.2, 0.4); ring(KNEE, ANKLE, 0.4, 8, 1.2, 0.42, 0.2); ring(KNEE, ANKLE, 0.75, 9, 0.95, 0.4, 0.1, 0.3);
  }
}
const PIT = armpit({ trunk: (x, y, z) => min(torso(x, y, z), leg(x, y, z)), arm, shoulder: SHOULDER, elbow: ELBOW, wide: 0.7 });
const body = (x, y, z) => PIT.slit(max(tufts(x, y, z, COAT, bare(x, y, z), 0.3), 0.75 - z, hypot(x, y, z - 6.5) - 3.75 - 0.9 * step(2, 3, hypot(x, y)) - 9 * step(9, 8.4, z)), x, y, z);

// ---------------------------------------------------------------- кисть, ступня: подушечки выпуклые

/// Подушечки в осях кисти: [вдоль, вбок, полуоси].
const PADS = [[1.05, -0.08, 0.72, 0.68], [2.75, 0.92, 0.42, 0.33], [3.0, 0.0, 0.44, 0.35], [2.6, -0.93, 0.4, 0.31], [1.6, 1.72, 0.36, 0.34]];
/// Лохмы на тыльной стороне кисти.
const KNUCKLES = [[-0.1, -0.7, 1.5], [-0.1, 0.05, 1.7], [-0.05, 0.7, 1.4], [0.75, -0.75, 1.2], [0.8, -0.1, 1.45], [0.75, 0.6, 1.25]].map(([f, s, l], i) => shag(HAND.sdf, HAND.place([f, 0, s]), HAND.N.map((c) => -c), add(add(F, HAND.N, -0.12), HAND.S, (rnd(i) - 0.5) * 0.5), l, 0.32, 0.2));
const hand = (x, y, z) => {
  let d = tufts(x, y, z, KNUCKLES, HAND.sdf(x, y, z), 0.2);
  if (d > 0.8) return d;
  const [f, n, s] = HAND.local([x, y, z]).map((c) => c / HAND.size);
  PADS.forEach(([pf, ps, a, b], i) => { d = melt(d, egg(f, n, s, pf, i ? (i === 4 ? 1.12 : 0.55) : 0.62, ps, a, 0.26, b) * HAND.size, 0.06); });
  return d;
};
const CLAWS = FEET.claws(0.85, 0.17).concat(HAND.claws(0.75, 0.15));

// ---------------------------------------------------------------- хвост, ошейник, репей

const girth = (t) => 0.62 + 0.72 * sin(PI * clamp(t / 5.2)) ** 0.8;
const SPINE = Array.from({ length: 21 }, (_, i) => { const t = i / 20 * 4.7; return { p: curve(TAIL, t), r: min(girth(t), 0.12 + (5 - t) * 0.9) * 0.85 }; });
const BRUSH = [];
for (let i = 0; i < 9; i++) {
  const t = 0.5 + i * 0.48, c = curve(TAIL, t), v = norm(sub(curve(TAIL, t + 0.05), curve(TAIL, t - 0.05))), up = cross([1, 0, 0], v), r = girth(t);
  for (let j = 0; j < 7; j++) { const a = (j + (i % 2) * 0.5) / 7 * 2 * PI + rnd(i * 9 + j) * 0.5, out = [cos(a), up[1] * sin(a), up[2] * sin(a)], l = 1.3 + 1.1 * rnd(i * 5 + j * 3), k = 0.4 + 0.2 * rnd(i + j * 7); BRUSH.push(tuft(add(c, out, r * 0.6), add(add(c, out, r * 0.95), v, l * 0.5), add(add(c, out, r * mix(1.35, 0.7, i / 8)), v, l), k, 0.02, SPIKE)); }
}
BRUSH.push(tuft(curve(TAIL, 4.0), TAIL[5], add(TAIL[5], [0.1, 0.9, 1.7]), 0.7, 0.06, SPIKE));
const tail = (x, y, z) => { let d = 1e9; for (let i = 0; i < 20; i++) d = min(d, cone(x, y, z, SPINE[i].p, SPINE[i + 1].p, SPINE[i].r, SPINE[i + 1].r)); return tufts(x, y, z, BRUSH, d, 0.35); };

/// Ошейник: ремень, наклонён к груди. Место: [наружу от ремня, вдоль по кругу, поперёк].
const strap = (x, y, z) => { const f = atan2(x, y); return [(hypot(x / 2.28, (y - 0.12) / 2.24) - 1) * 2.25, f, z - 9.75 + 0.2 * y]; };
const collar = (x, y, z) => { const [r, , h] = strap(x, y, z); return hypot(max(abs(r - 0.12) - 0.1, 0), max(abs(h) - 0.46, 0)) - 0.09; };
const BUCKLE = 0.24;
const buckle = (x, y, z) => {
  const [r, f, h] = strap(x, y, z), s = (f - BUCKLE) * 2.4, frame = box(s, r - 0.32, h, 0.82, 0.14, 0.72, 0.1);
  let d = max(frame, -box(s, r - 0.32, h, 0.5, 0.4, 0.4, 0.08));
  d = min(d, cone(s, r, h, [-0.55, 0.42, 0], [0.62, 0.42, 0], 0.11, 0.09));
  // кольцо и медалька
  const ring = hypot(hypot(x - TAG[0][0], z - TAG[0][2] + 0.18) - 0.27, y - TAG[0][1]) - 0.08;
  return min(d, ring);
};
const tag = (x, y, z) => { const r = hypot(x - 0.6, z - 7.95), u = y - 3.05; return max(hypot(max(r - 0.52, 0), max(abs(u) - 0.05, 0)) - 0.08, 0.1 - hypot(x - 0.6, z - 8.38)); };
/// Репей: колючие шарики, прицепились к боку, бедру и уху.
const land = (o, dir, sdf) => { let h = 0; while (h < 7 && sdf(...add(o, dir, h)) < 0) h += 0.03; return add(o, dir, h + 0.12); };
const BURRS = [[land([0, 0, 7.2], norm([-0.97, 0.05, 0]), body), 0.5], [land([0, 0, 6.3], norm([-0.8, -0.62, 0]), body), 0.4], [land([1.5, 0, 4.6], norm([0.9, 0.35, 0]), body), 0.42]];
const THORNS = Array.from({ length: 26 }, (_, i) => { const z = 1 - (2 * i + 1) / 26, r = hypot(1, 0) * Math.sqrt(1 - z * z), a = i * 2.39996; return [r * cos(a), r * sin(a), z]; });
const burrs = (x, y, z) => { let d = 1e9; for (const [c, r] of BURRS) { const p = [x - c[0], y - c[1], z - c[2]], l = hypot(...p); if (l > r * 2.4) { d = min(d, l - r * 1.7); continue; } const k = max(...THORNS.map((t) => dot(t, p))) / (l || 1); d = min(d, (l - r * (0.72 + 0.75 * max(k, 0) ** 46)) * 0.6); } return d; };

// ---------------------------------------------------------------- привязка к костям

const armK = PIT.share;
const bodyW = (p) => {
  const q = [abs(p[0]), p[1], p[2]], s = side(p), k = armK(q);
  const right = step(-0.6, 0.6, p[0]), low = step(5.6, 3.7, p[2] - 0.12 * q[0]) * (1 - k);
  return [
    ...chain(p, ['hips', 'spine', 'chest', 'neck'], [[0, 0, 6.0], [0, 0, 7.6], [0, 0, 9.9]], [[0, 0, 1], [0, 0, 1], [0, 0, 1]], [0.8, 0.9, 0.8]).map(([n, w]) => [n, w * (1 - k) * (1 - low)]),
    ...chain(q, ['arm' + s, 'fore' + s], [ELBOW], [bend(SHOULDER, ELBOW, WRIST)], [0.7]).map(([n, w]) => [n, w * k]),
    ...chain(q, ['thigh', 'shin'], [KNEE], [bend(HIP, KNEE, ANKLE)], [0.8]).flatMap(([n, w]) => [[n + 'R', w * low * right], [n + 'L', w * low * (1 - right)]]),
  ];
};
const headW = (p) => { const n = step(11.3, 10.1, p[2]) * step(2.9, 2.2, hypot(p[0], p[1])); return [['neck', n], ['head', 1 - n]]; };
const earW = (p) => { const i = p[0] > 0 ? 0 : 1, t = along(p, EARS[i].p)[1], a = step(0.9, 2.1, t), b = step(2.5, 3.5, t); return [['head', 1 - a], [`end${i}a`, a * (1 - b)], [`end${i}b`, a * b]]; };
const tongueW = (p) => { const t = along(p, TONGUE)[1], a = step(1.6, 2.5, t), b = step(2.6, 3.4, t); return [['head', 1 - a], ['end2a', a * (1 - b)], ['end2b', a * b]]; };
const tailW = (p) => { const t = TAILS.at(p), out = []; let left = 1; ['hips', 'tail0', 'tail1', 'tail2', 'tail3'].forEach((n, i) => { const s = step(i - (i ? 0.55 : 0.1), i + 0.55, t); out.push([n, left * (1 - s)]); left *= s; }); return [...out, ['tail4', left]]; };

const headFlow = (p) => nearest([HAIR, NAPE, FRINGE, STACHE, BROWS].flat(), p, 0.3, norm(add(sub(p, [0, 9.6, 13.4]), [0, -2.5, -1])));
const bodyFlow = (p) => { const q = [abs(p[0]), p[1], p[2]], k = armK(q), d = norm(sub(WRIST, SHOULDER)); return nearest(COAT, p, 0.3, k > 0.5 ? [d[0] * Math.sign(p[0]), d[1], d[2]] : [0, -0.1, -1]); };

// ---------------------------------------------------------------- части

const M = { FUR: 0, BODY: 1, EAR: 2, PAW: 3, FOOT: 4, TAIL: 5, TONGUE: 6, STRAP: 7, BURR: 8 };
const PARTS = [
  { name: 'голова', mat: M.FUR, head: true, sdf: headIn, lo: [-7.4, -7.2, 7.9], hi: [7.4, 9.0, 21.4], cell: 0.165, bones: headW, flow: headFlow, aux: (p) => { const b = tufts(...p, BROWS, 1e9, 0.01), l = tufts(...p, LIGHT, 1e9, 0.01); return [clamp(skull(...p), -2, 2), b < l ? clamp(1.1 - b * 1.6) : -clamp(1.1 - l * 1.6) * step(0.1, 0.55, tipOf(p, LIGHT))]; } },
  { name: 'уши', mat: M.EAR, head: true, sdf: ears, lo: [-8.4, -3.2, 11.6], hi: [8.4, 3.4, 19.4], cell: 0.16, bones: earW, flow: (p) => { const e = EARS[p[0] > 0 ? 0 : 1]; return nearest(e.t, p, 0.2, along(p, e.p)[3]); }, aux: (p) => { const e = EARS[p[0] > 0 ? 0 : 1], [, t, c, d] = along(p, e.p); let n = norm(cross(d, e.u)); if (dot(n, [e.s, 0.5, 0.6]) < 0) n = n.map((k) => -k); return [dot(sub(p, c), n), t]; } },
  { name: 'нос', mat: MAT.NOSE, head: true, sdf: nose, lo: [-1.6, 6.7, 12.7], hi: [1.6, 9.3, 15.3], cell: 0.115, bones: only('head') },
  { name: 'глаза', mat: MAT.EYE, head: true, sdf: eyes, lo: [-3.5, 1.1, 13.3], hi: [3.5, 4.6, 16.7], cell: 0.18, bones: only('head') },
  { name: 'зубы', mat: MAT.TEETH, head: true, sdf: teeth, lo: [-3.4, 2.4, 10.7], hi: [3.4, 8.4, 14.2], cell: 0.1, bones: only('head') },
  { name: 'язык', mat: M.TONGUE, head: true, sdf: tongue, lo: [-1.4, 3.1, 9.0], hi: [1.6, 8.4, 12.5], cell: 0.115, bones: tongueW },
  { name: 'тело', mat: M.BODY, sdf: body, lo: [-7.9, -4.4, 0.5], hi: [7.9, 4.4, 12.6], cell: 0.175, bones: bodyW, flow: bodyFlow, aux: (p) => { const q = [abs(p[0]), p[1], p[2]]; return [along(q, ARM)[1], armK(q)]; } },
  { name: 'кисть', mat: M.PAW, sdf: hand, lo: [4.4, -2.8, 0.4], hi: [9.9, 3.4, 6.3], cell: 0.135, bones: HAND.bones, twin: true, flow: (p) => nearest(KNUCKLES, p, 0.12, F), aux: (p) => HAND.local(p) },
  { name: 'ступня', mat: M.FOOT, sdf: FEET.sdf, lo: [0.2, -2.3, -0.3], hi: [3.8, 4.2, 3.2], cell: 0.15, bones: FEET.bones, twin: true, flow: () => [0, 1, 0] },
  { name: 'когти', mat: MAT.CLAW, tiny: true, sdf: (x, y, z) => tufts(x, y, z, CLAWS, 1e9, 0.01), lo: [0.4, -2.4, 0], hi: [10.2, 4.8, 4.6], cell: 0.09, bones: (p) => (p[2] < 1.1 && p[1] > 2.2 && p[0] < 3.7 ? [['toeR', 1]] : HAND.bones(p)), twin: true },
  { name: 'хвост', mat: M.TAIL, sdf: tail, lo: [-3.2, -8.6, 3.6], hi: [3.2, -0.6, 15.0], cell: 0.17, bones: tailW, flow: (p) => nearest(BRUSH, p, 0.1, TAILS.flow(p)), aux: (p) => [TAILS.at(p), 0] },
  { name: 'ошейник', mat: M.STRAP, head: true, sdf: collar, lo: [-3, -2.9, 8.3], hi: [3, 3.1, 11.2], cell: 0.12, bones: () => [['neck', 0.5], ['chest', 0.5]], aux: (p) => strap(...p).slice(1) },
  { name: 'пряжка', mat: MAT.GOLD, head: true, sdf: buckle, lo: [-1.4, 1.6, 8.1], hi: [2.4, 3.6, 10.6], cell: 0.085, bones: () => [['neck', 0.5], ['chest', 0.5]] },
  { name: 'медалька', mat: MAT.GOLD, head: true, sdf: tag, lo: [-0.3, 2.7, 7.1], hi: [1.5, 3.4, 8.8], cell: 0.08, bones: only('end3a') },
  { name: 'репей', mat: M.BURR, tiny: true, sdf: burrs, lo: [-5, -4.2, 3.4], hi: [5, 3, 8.4], cell: 0.08, bones: (p) => bodyW(BURRS.map(([c]) => c).sort((a, b) => hypot(...sub(a, p)) - hypot(...sub(b, p)))[0]) }, // шарик твёрдый: веса его середины
  ...PISTOL,
];

// ---------------------------------------------------------------- краска

const v3 = (p) => `vec3(${p.map((c) => c.toFixed(3))})`, f3 = (x) => x.toFixed(3);
const glsl = {
  common: `
const vec3 EYE=${v3(EYE)},WRIST=${v3(WRIST)},HF=${v3(HAND.F)},HN=${v3(HAND.N)},HS=${v3(HAND.S)};const float HK=${f3(HAND.size)};
float around(vec3 p){return atan(p.x,max(p.y-${f3(JAW)},.05));}
float drop(vec3 p){float a=around(p);return dot(${v3(MOUTH)},vec3(1.,a,a*a))-p.z;}
float gapAt(float a){return ${f3(GAPE)}*pow(max(1.-a*a/${f3(WIDE * WIDE)},0.),.75);}
float lip(vec3 p){float u=drop(p);return max(-u,u-gapAt(around(p)))-.02+max(abs(around(p))-${f3(WIDE)},0.)*1.5;}
float slit(vec2 e){return max(max(e.y-.68-.24*e.x+.24*e.x*e.x,-e.y-.98-.04*e.x+.33*e.x*e.x),abs(e.x+.05)-1.4+.35*e.y*e.y);}
`,
  furry: [0, 1, 2, 5],
  pen: `float pen(vec3 r,int m,float w){if(m==3||m==4)w*=.9;if(m==8)w*=.5;if(m==6||m==7)w*=.7;
 if(m==0){w*=ss(1.8,2.4,length(vec3(abs(r.x),r.yz)-EYE));if(r.y>2.7&&r.z<14.&&abs(around(r))<1.2)w*=ss(-.05,.35,lip(r));}
 return w;}`,
  paint: `
const int CARAMEL=0xc4813f,TAN=0xd9a05c,CREAM=0xf4e6c8,CHEST=0x7c4826,DEEP=0x5a3018;
/// Две шерсти: карамель и сливки, m — сколько сливок.
vec3 mutt(float m,float e){vec3 a=mix(C(CARAMEL),C(TAN),ss(.42,.75,n1)*.7);a=mix(a,C(0x9a5c2a),ss(.0,-.32,e)*.5);vec3 b=mix(C(CREAM),C(0xe2c99c),ss(-.05,-.34,e)*.6);return mix(a,b,m);}
void head(){coat(10.,3.8);float e=h-.5,x=abs(q.x);vec3 p=q;
 // сливки: морда, проточина до чёлки, низ щёк
 float blaze=x-.5-.5*ss(3.4,5.,p.y)+e*.9+2.*ss(15.1,15.5,p.z)*ss(17.5,17.1,p.z),muz=3.5-p.y+.55*(x-1.2)+max(p.z-14.4,0.)*1.7+e*1.2,jowl=p.z-12.9-.35*max(p.y,-2.)+e*1.1;
 float m=1.-cut(min(min(muz,jowl),max(blaze,-p.y-.5)));
 m=max(max(m,cut(-aux.y-.45+e*.6)),1.-cut(max(3.5-p.y,p.z-14.)+e*.8));
 c=mutt(m,e);
 // пятно вокруг левого глаза
 vec3 k=(p-vec3(-2.3,2.6,15.4))*vec3(.62,.4,.6);float spot=length(k)-1.12+e*.35;c=mix(c,mix(C(CHEST),C(0x9a5e34),ss(.45,.8,n1)*.6),(1.-cut(spot))*step(-.4,aux.y));
 // брови — тёмные клочья
 c=mix(c,mix(C(DEEP),C(0x8a5530),ss(-.1,.3,e)*.6),1.-cut(.55-aux.y+e*.7));
 vec2 g=vec2(x-EYE.x,p.z-EYE.z);float near=length(vec3(x,p.yz)-EYE),s=slit(g),front=step(EYE.y-.4,p.y)*(1.-ss(1.92,2.02,near));
 float lash=(1.-cut(s-.12-.08*step(0.,g.y)))*front;
 // пасть: тёмная глубина, губа обведена
 bool mouth=p.y>2.5&&p.z<14.4&&x<3.5&&abs(around(p))<${f3(WIDE)}+.4;
 if(mouth&&aux.x<.25&&aux.y<.5){float l=lip(p),in_=1.-cut(l-.02);c=mix(c,mix(C(0x7a2226),C(0x25090c),ss(-.25,-.9,aux.x)),in_);ink=max(ink,(1.-ss(.1,.17,l))*ss(-.3,-.05,aux.x));if(in_>.5){fur=false;}}
 // точки усов на брылях и складка под носом
 for(int i=0;i<3;i++){vec3 r=vec3(1.05+.42*float(i),0.,13.05+.24*float(i%2));float d=length(vec2(x,p.z)-r.xz);c=mix(c,INK,(1.-ss(.09,.13,d))*step(6.3,p.y)*(1.-ss(.15,.35,aux.x))*step(aux.y,.5));}
 ink=max(ink,line(p.x,.055)*step(6.8,p.y)*step(12.2,p.z)*step(aux.y,.5));
 if(fur)strands();c=mix(c,INK,lash*.8);ink=max(ink,lash*.98);
 rimK=ss(1.9,2.7,near)*mix(.2,.7,ss(4.,1.,p.y));rimT=.1;fold=vec2(.2,.48);foldH=0.;foldK=mix(.9,.4,step(.4,aux.y));}
bool paint(){
 if(mat==0)head();
 else if(mat==1){coat(9.,3.4);float e=h-.5,x=abs(q.x),t=aux.x,a=aux.y; // спина и плечи карамельные, грудь, предплечья и голени — сливки
  float chest=-(q.y-.55-.5*max(x-1.3,0.)+.12*(q.z-7.))+e*1.6;
  float leg=q.z-3.3+1.1*ss(1.2,2.8,x-.5*q.y)*-1.+e*1.9;
  float trunk=min(chest,leg);trunk=min(trunk,x-1.5-.45*q.y+e*1.5+3.*max(q.z-5.4,0.));
  float m=mix(1.-cut(trunk),1.-cut(1.2-t+e*.5),step(.5,a));
  c=mutt(m,e);c=mix(c,C(0x9a5c2a),ss(-1.2,-2.4,q.y)*(1.-m)*.45);strands();fold=vec2(.22,.52);foldH=0.;foldK=.85;rimK=.6;
  if(q.z>9.3&&length(q.xy)<2.3){c=mix(C(CREAM),C(0xd8bd8c),n1);strands();ao=mix(ao,.9,ss(9.3,9.6,q.z));}} // срез шеи виден только его глазами
 else if(mat==2){coat(9.,3.2);float e=h-.5; // уши каштановые, изнанка темнее
  c=mix(C(CHEST),C(0xa2683a),ss(.45,.8,n1)*.6);c=mix(c,C(DEEP),ss(.05,-.15,aux.x)*.75+ss(3.2,4.4,aux.y+e)*.35);strands();fold=vec2(.24,.55);foldH=0.;rimK=.8;}
 else if(mat==3){coat(11.,4.2);vec3 w=vec3(abs(q.x),q.yz)-WRIST,k=vec3(dot(w,HF),dot(w,HN),dot(w,HS))/HK; // сливочные лапы, подушечки
  c=mutt(1.,h-.5);strands();float pad=9.;
  ${PADS.map(([f, s, a, b]) => `pad=min(pad,(length((k.xz-vec2(${f3(f)},${f3(s)}))/vec2(${f3(a)},${f3(b)}))-1.)*${f3(min(a, b))});`).join('')}
  float under=step(.28,k.y),on=(1.-cut(pad))*under;c=mix(c,mix(C(0x8b5a4c),C(0xb07a66),n1),on);ink=max(ink,line(pad,.04)*under*.85);if(on>.5){fur=false;gloss=.25;}
  fold=vec2(.1,.28);foldH=0.;rimK=.7;}
 else if(mat==4){coat(11.,4.2);c=mutt(1.,h-.5);strands();c=mix(c,C(0x8b5a4c),ss(.12,.04,q.z));fold=vec2(.1,.28);foldH=0.;rimK=.7;}
 else if(mat==5){coat(9.,3.4);float e=h-.5;c=mutt(cut(aux.x-3.5+e*1.3),e);strands();fold=vec2(.24,.55);foldH=0.;rimK=.7;}
 else if(mat==6){c=mix(C(0xe0626a),C(0xf08d86),ss(.4,.8,n1)*.6);c=mix(c,C(0xa8323e),ss(5.6,4.2,q.y));ink=max(ink,line(q.x-.1*ss(11.5,9.7,q.z)*2.,.035)*step(5.8,q.y)*ss(9.55,9.9,q.z)*.8);gloss=.7;rimK=.5;}
 else if(mat==7){float s=aux.x*2.3;c=C(0xb8302a)*(.82+.32*n1);ink=max(ink,line(abs(aux.y)-.36,.022)*step(.35,fract(s*2.6))*.75);
  float hole=length(vec2(mod(s+.2,.75)-.375,aux.y));ink=max(ink,(1.-cut(hole-.09))*step(.55,s)*step(s,3.4));gloss=.35;ridge=1.2;}
 else if(mat==8){c=mix(C(0x5c6a2c),C(0x9a8a44),ss(.3,.7,noise(q*7.)));fold=vec2(.05,.2);rimK=.6;}
 else if(mat==20){vec2 g=vec2(abs(q.x)-EYE.x,q.z-EYE.z);eye(EYE,.68+.24*g.x-.24*g.x*g.x,-1.1-.04*g.x+.33*g.x*g.x,.5,.27,C(0xb0692a),C(0x6a3512),C(0xb87a42));ink=cut(slit(g)+.06);}
 else if(mat==21){plain();c*=mix(.7,1.,ss(.1,.5,ao));}
 else return false;
 return true;}`,
};

export default {
  key: 'blokha', name: 'Блоха', alt: 'Дворняга Блоха', rig, parts: PARTS, glsl,
  page: {
    mid: 9.3, face: 14.6, pace: { walk: { cycle: 0.98, reach: 4.0, stance: 0.6 }, run: { cycle: 0.58, reach: 4.6, stance: 0.34 } },
    moves: {
      /// Стоит вразвалку, дышит с языком наружу; иногда чешет за ухом.
      idle(t) {
        const k = step(0.62, 0.78, sin(t * 0.5 - 1.7)), pant = (0.4 + 0.6 * step(-0.2, 0.3, sin(t * 0.6))) * (1 - k), b = sin(t * 9) * pant, s = sin(t * 0.9), itch = sin(t * 26) * k, g = step(0.3, 0.5, sin(t * 0.47 + 0.6)) * (1 - k);
        return pose({
          hz: -0.7 + b * 0.05 + itch * 0.04, hx: s * 0.18 * (1 - k) - 0.35 * k, hr: s * 0.03 - 0.06 * k, hw: 0.08, hp: -0.06, sp: -0.12 + b * 0.028, sr: -s * 0.04 + 0.12 * k, sw: -0.1, gp: 0.05 + b * 0.035 - 0.05 * k, gr: s * 0.06 + (0.34 + itch * 0.05) * k, gw: g * 0.34 - 0.1 * k, ex: g * 0.3, er: 0,
          FRx: 2.7, FLx: 2.75, FRy: -0.2, FLy: 0.45, FRw: 0.42, FLw: 0.38, FRk: 0.55, FLk: 0.55,
          ARx: mix(2.2, 2.7, k) + itch * 0.12, ARy: mix(1.9, 1.5, k), ARz: mix(-2.8, 3.1, k) + b * 0.06 + itch * 0.35, pRx: 1, pRy: mix(-1, 0.1, k), pRz: mix(-0.5, -0.8, k), uR: k, fRx: -0.35, fRy: -0.1, fRz: 1, nRx: -1, nRy: -0.1, nRz: -0.35, cR: mix(0.85, 0.45, k),
          ALx: 2.1, ALy: 2.6, ALz: -2.2 + b * 0.06, pLx: 1, pLy: -0.9, pLz: -0.6, cL: 0.85, lid: k * 0.55 + pant * 0.05,
        });
      },
      /// Тяжёлый пружинистый шаг: проседает на каждую лапу, голова кивает.
      walk(ph) {
        const a = ph * TAU, c = cos(a), s = sin(a), c2 = cos(2 * a - 0.9), o = {
          hz: -0.62 - c2 * 0.34, hx: sin(a + 0.15) * 0.42, hr: sin(a + 0.15) * 0.11, hw: c * 0.2, hp: -0.05, sp: -0.12 + c2 * 0.05, sr: -s * 0.2, sw: -c * 0.36, gp: 0.05 + cos(2 * a - 1.7) * 0.07, gr: s * 0.09, gw: c * 0.07,
          ARx: 2.0, ARy: 0.8 - c * 2.2, ARz: -3.2 + 0.6 * c * c - c * 0.3, ALx: 2.0, ALy: 0.8 + c * 2.2, ALz: -3.2 + 0.6 * c * c + c * 0.3, pRy: -1, pLy: -1, cR: 0.55, cL: 0.55, wR: 0.25, wL: 0.25,
        };
        legs(o, ph, [[0, 2.0, 0, 0.4], [0.09, 1.4, 0, 0.02], [0.35, -0.33, 0, 0], [0.48, -1.2, 0, -0.3], [0.6, -2.0, 0.05, -0.85], [0.7, -1.7, 0.85, -1.0], [0.82, 0.5, 1.25, -0.3], [0.93, 2.1, 0.6, 0.4]], 2.05, 0.26, 0.35);
        return pose(o);
      },
      /// Бежит вприпрыжку: толчок выше обычного, через раз — ещё выше.
      run(ph) {
        const o = run(ph), a = ph * TAU, up = cos(2 * a - 0.34 * TAU + PI), skip = cos(a - 0.67 * TAU);
        return { ...o, hz: o.hz + up * 0.3 + max(up, 0) * skip * 0.45, hr: o.hr + sin(a) * 0.08, gp: o.gp - 0.02 + up * 0.08, gr: o.gr + sin(a) * 0.1, lid: 0.06 };
      },
    },
    /// Уши, язык и медалька на пружинах; хвост виляет всегда, на бегу мельче.
    tune(p, a, dt) {
      const f = a.flop ??= { r: [0, 0], b: [0, 0], y: [0, 0], w: 0, v: 0 }, v = a.d.hv, az = clamp((v[2] - f.v) / max(dt, 1e-4), -260, 260);
      f.v = v[2];
      const pull = (s, to, k, c, push) => { s[1] += ((to - s[0]) * k - s[1] * c + push) * dt; s[0] = clamp(s[0] + s[1] * dt, -0.9, 1.3); };
      const wind = clamp(a.speed / 26, 0, 1.7);
      pull(f.r, wind * 0.1, 160, 9, -az * 0.26 - v[2] * 1.6); pull(f.b, f.r[0] * 0.7, 120, 7, -az * 0.2); pull(f.y, wind, 60, 10, 0);
    },
    drive(put, { Q, B, REST, p, d, actor: a }) {
      const f = a.flop, wind = f.y[0], t = a.t, run = a.move * a.fast * (1 - a.sit), calm = a.hat ? 0.3 : 1; // шапка уши придерживает
      [1, -1].forEach((m, i) => {
        const n = B[`end${i}a`], k = i ? 1.15 : 1, w = sin(t * (6 + wind * 9) + i * 1.3) * (0.02 + 0.09 * wind);
        put(n, qmul(Q[B.head], euler((-wind * 0.42 - p.er * 0.5 + w) * calm, (-m * k * (f.r[0] * 0.8 + 0.12 * wind) + p.gr * 0.5) * calm, 0)));
        put(B[`end${i}b`], qmul(Q[n], euler(-wind * 0.3 + w * 1.6, -m * k * (f.b[0] - f.r[0] * 0.3) * 0.9, 0)));
      });
      const n = B.end2a, pant = sin(t * 9 - 0.8) * 0.09 * (1 - a.move), side = sin(a.ph * TAU) * 0.3 * a.move;
      put(n, qmul(Q[B.head], euler(clamp(f.r[0] * 0.55, -0.1, 0.8) + pant - p.gp * 0.4, side * 0.5 + wind * 0.12, 0)));
      put(B.end2b, qmul(Q[n], euler(clamp(f.b[0] * 0.7, -0.25, 1) + pant * 1.5 + wind * 0.15, side + wind * 0.2, 0)));
      put(B.end3a, qmul(Q[B.neck], euler(clamp(f.r[0] * 0.5, -0.05, 1) - (p.hp + p.sp) * 0.7, sin(a.ph * TAU + 0.6) * 0.3 * a.move, 0)));
      const joy = mix(mix(0.75, 1, a.move), 0.6, run) * (1 - a.sit * 0.55), rate = mix(9, 14, run);
      a.rig.REL.forEach((bent, i) => { const q = B['tail' + i]; put(q, qmul(Q[a.rig.UP[q]], euler((i ? -p.tc + bent * p.tu * 0.6 : -p.tp * 0.7) + d.tail[i][0], 0, sin(t * rate - i * 0.45) * (0.2 + 0.03 * i) * joy + d.tail[i][1]))); });
    },
  },
};
