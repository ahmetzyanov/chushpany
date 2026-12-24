// Фифа — лиса с пустыря: высокие уши, длинная морда, хитрая ухмылка, хвост больше неё самой, бомбер нараспашку.
import { min, max, abs, hypot, sin, cos, exp, atan2, PI, clamp, mix, step, add, sub, dot, cross, norm, melt, carve, egg, cone, tuft, tufts, shag, flip, side, only, bend, chain, along, curve, stripe, hairs, SPIKE, skeleton, paws, feet, tails, PISTOL, MAT } from './kit.mjs';

// ---------------------------------------------------------------- суставы

const NECK = [0, 0.1, 10.7];
const SHOULDER = [2.2, 0, 8.85], ELBOW = [4.3, -0.3, 6.85], WRIST = [6.1, 0.2, 5.0];
const HIP = [1.3, 0, 5.5], KNEE = [1.6, 0.45, 3.25], ANKLE = [1.7, -0.15, 0.95], BALL = [1.7, 1.35, 0.42];
const EAR = [2.45, -0.5, 15.7], EAR_TIP = [4.35, -1.3, 21.9];
const TAIL = [[0, -1.7, 5.6], [0, -3.9, 4.7], [0, -6.4, 4.7], [0, -8.7, 6.0], [0, -10.1, 8.3], [0, -10.5, 11.1], [0, -9.7, 14.1], [0, -7.7, 16.9]];
const HAND = paws({ elbow: ELBOW, wrist: WRIST, size: 0.92 }), FEET = feet({ ankle: ANKLE, ball: BALL, size: 0.96 }), TAILS = tails(TAIL);
const { F } = HAND;
const rig = skeleton({
  at: { hips: [0, 0, 5.6], spine: [0, 0, 6.6], chest: [0, 0, 7.9], neck: [0, -0.1, 9.8], head: NECK, ear: EAR, shoulder: SHOULDER, elbow: ELBOW, wrist: WRIST, hip: HIP, knee: KNEE, ankle: ANKLE, ball: BALL },
  hand: HAND, tail: TAIL, legs: { low: 1.2, high: 5.4, lift: 1.6 }, heel: [1.7, -1.45, 0],
});

/// Прядь: главный клок и тонкие спутники по бокам — шерсть острая, а не лепестками.
const lock = (a, b, c, r, k = 1) => {
  const d = norm(sub(c, a)), u = norm(cross(d, abs(d[2]) < 0.8 ? [0, 0, 1] : [0, 1, 0])), v = cross(d, u), l = hypot(...sub(c, a));
  const o = (x, y, z) => add(add(add([0, 0, 0], u, x), v, y), d, z);
  return [tuft(a, b, c, r), tuft(add(a, o(0.35 * r * k, 0.75 * r * k, 0)), add(b, o(0.45 * r * k, 1.0 * r * k, -0.05 * l)), add(c, o(0.5 * r * k, 1.35 * r * k, -0.26 * l)), r * 0.62), tuft(add(a, o(-0.3 * r * k, -0.75 * r * k, 0)), add(b, o(-0.3 * r * k, -1.0 * r * k, -0.09 * l)), add(c, o(-0.35 * r * k, -1.3 * r * k, -0.38 * l)), r * 0.56)];
};
const both = (list) => list.flatMap((s) => { return [s, { ...s, p: s.p.map(flip), mid: flip(s.mid) }]; });

// ---------------------------------------------------------------- голова

const EYE = [1.72, 2.55, 13.75], EYE_R = 1.55, MID = [0, 0, 13.3];
const root_ = (a, k = 0.8) => add(MID, sub(a, MID), k);
const CHEEKS = both([
  [[3.2, 0.7, 14.5], [4.7, -0.7, 14.7], [6.1, -2.5, 14.9], 0.8],
  [[3.3, 0.9, 13.2], [5.2, -0.1, 13.0], [7.2, -1.9, 12.9], 0.95],
  [[3.1, 1.1, 12.0], [4.9, 0.4, 11.4], [6.7, -1.0, 10.7], 0.95],
  [[2.4, 1.5, 11.2], [3.7, 1.2, 10.2], [4.9, 0.3, 9.1], 0.8],
].flatMap(([a, b, c, r]) => lock(root_(a), b, c, r)));
const CREST = [
  ...lock([0.1, 1.5, 15.9], [0.4, 0.9, 17.3], [0.15, -0.9, 18.8], 0.66),
  tuft([-0.5, 2.0, 15.9], [-0.75, 1.8, 16.9], [-0.7, 0.8, 17.9], 0.5), tuft([0.7, 1.9, 15.9], [1.05, 1.5, 16.8], [1.1, 0.4, 17.5], 0.46),
  ...lock([-0.9, 0.9, 15.8], [-1.2, 0.2, 17.1], [-1.3, -1.8, 17.8], 0.7),
  ...lock([1.0, 0.7, 15.8], [1.3, 0.0, 17.0], [1.3, -2.0, 17.6], 0.68),
  ...lock([0.0, -1.6, 16.0], [0.0, -3.1, 16.7], [0.1, -4.9, 16.6], 0.75),
];
const earAxis = norm(sub(EAR_TIP, EAR)), earLen = hypot(...sub(EAR_TIP, EAR));
const earN = norm(sub([0.5, 0.87, 0], earAxis.map((c) => c * dot([0.5, 0.87, 0], earAxis)))), earS = cross(earAxis, earN);
const EAR_IN = both([
  [[1.35, 0.3, 15.4], [1.75, 0.75, 16.7], [2.6, 0.35, 18.6], 0.52],
  [[1.9, 0.5, 15.2], [2.3, 0.95, 16.4], [2.95, 0.6, 17.7], 0.5],
  [[2.6, 0.45, 15.0], [3.0, 0.85, 16.2], [3.5, 0.45, 17.5], 0.5],
  [[3.3, 0.2, 14.9], [3.75, 0.45, 16.0], [4.1, 0.0, 17.2], 0.46],
].map(([a, b, c, r]) => tuft(a, b, c, r, 0.02, SPIKE)));
/// Ухо: узкий острый лист, вогнутый спереди. Возвращает [тело, выемка].
const ear = (x, y, z) => {
  const p = [x - EAR[0], y - EAR[1], z - EAR[2]], t = dot(p, earAxis), s = dot(p, earS), n = dot(p, earN) - 0.16 * s * s;
  const at = (r0, r1, shift, thick, from) => {
    const h = clamp((t - from) / (earLen - from - r1)), r = mix(r0, r1, h) + 0.3 * sin(PI * h) * r0 / 1.7;
    return (hypot(t - from - h * (earLen - from - r1), s, (n - shift * r / r0) * thick) - r) / 1.35;
  };
  return [at(1.85, 0.22, 0, 2.1, 0), at(1.4, 0.12, 0.62, 1.75, 0.5)];
};

const bare = (x, y, z) => melt(egg(x, y, z, 0, -0.1, 13.6, 3.95, 3.8, 3.35), egg(abs(x), y, z, 2.2, 1.0, 12.4, 2.1, 2.3, 1.85), 1.3);
/// Затылок: пряди черепицей от макушки к шее.
const NAPE = shag(bare, { mid: MID, from: 0.65, to: 2.6, lift: 0.5, len: 3.0, r: 0.74, gap: 1.45, keep: (p) => p[1] < -0.5 && ear(abs(p[0]), p[1], p[2])[0] > 0.3 });
/// Рот — по углу вокруг морды, как у енота: черта вдоль всей длинной морды, справа ухмылка.
const SMILE = [11.72, -0.35, 1.05], GRIN = [0.2, 1.02], JAW = 2.0, GAPE = 0.46;
const round = (x, y) => atan2(x, max(y - JAW, 0.05));
const lip = (x, y, z) => {
  const a = round(x, y), t = (a - GRIN[0]) / (GRIN[1] - GRIN[0]);
  return abs(z - SMILE[0] - SMILE[1] * a - SMILE[2] * a * a) - (t < 0 || t > 1 ? -1 : GAPE * sin(PI * t ** 1.35) ** 0.8 - 0.03);
};
/// Разрез глаза: прищур, внешний угол вздёрнут. Меньше нуля — открыто.
const slit = (ex, ez) => max(ez - 0.34 - 0.42 * ex + 0.1 * ex * ex, -ez - 0.74 + 0.2 * ex + 0.26 * ex * ex, ex - 1.42 + 0.3 * (ez - 0.45) ** 2, -ex - 1.35);
const skull = (x, y, z) => {
  const a = abs(x);
  let d = egg(x, y, z, 0, -0.1, 13.6, 3.95, 3.8, 3.35);
  d = melt(d, egg(a, y, z, 2.2, 1.0, 12.4, 2.1, 2.3, 1.85), 1.3);
  // морда: длинный клин, снизу челюсть
  d = melt(d, cone(a * 0.96, y, z, [0, 2.4, 12.75], [0, 7.1, 12.35], 2.1, 1.0), 1.3);
  d = melt(d, egg(a, y, z, 0.7, 6.4, 12.1, 0.86, 1.3, 0.75), 0.45);
  d = melt(d, cone(x, y, z, [0, 2.2, 11.5], [0, 6.15, 11.4], 1.6, 0.68), 0.55);
  d = melt(d, cone(x, y, z, [0, 3.4, 13.75], [0, 6.9, 12.95], 0.85, 0.58), 0.8);
  d = melt(d, hypot(a - EYE[0], y - EYE[1], z - EYE[2]) - EYE_R - 0.2, 0.4);
  d = melt(d, cone(a, y, z, [0.45, 4.15, 14.15], [3.2, 2.35, 15.3], 0.46, 0.2), 0.5);
  d = tufts(x, y, z, CHEEKS, d, 0.42);
  d = tufts(x, y, z, CREST, d, 0.45);
  d = tufts(x, y, z, NAPE, d, 0.22);
  const [body, hole] = ear(a, y, z);
  d = melt(d, carve(body, hole, 0.22), 0.5);
  d = tufts(x, y, z, EAR_IN, d, 0.32);
  const ex = a - EYE[0], ez = z - EYE[2], ball = hypot(ex, y - EYE[1], ez);
  d = carve(d, max(slit(ex, ez), ball - EYE_R - 0.32, EYE[1] - y), 0.1);
  return max(d, EYE_R + 0.01 - ball);
};
const headIn = (x, y, z) => {
  let d = skull(x, y, z);
  if (y > 2 && z < 14 && abs(x) < 3 && d > -1.2 && d < 1) d = carve(d, max(lip(x, y, z), -0.55 - d, 2.3 - y), 0.09);
  return melt(d, cone(x, y, z, [0, 0, 9.2], [0, 0.1, 11.5], 1.45, 1.9), 0.5);
};
const teeth = (x, y, z) => { const d = skull(x, y, z); return max(d + 0.17, -d - 0.8, lip(x, y, z) - 0.1, 2.2 - y); };
const nose = (x, y, z) => {
  let d = melt(egg(x, y, z, 0, 7.75, 12.9, 0.86, 0.72, 0.58), egg(x, y, z, 0, 7.9, 12.5, 0.38, 0.48, 0.46), 0.42);
  return carve(d, egg(abs(x), y, z, 0.42, 8.38, 12.72, 0.18, 0.28, 0.12), 0.09);
};
const eyes = (x, y, z) => hypot(abs(x) - EYE[0], y - EYE[1], z - EYE[2]) - EYE_R;
/// Усы — с подушечек по бокам носа, над чертой рта.
const pad = (x, z) => { let y = 11; while (skull(x, y, z) > 0) y -= 0.02; return [x, y, z]; };
const ROOTS = [pad(0.95, 12.68), pad(1.2, 12.52), pad(1.0, 12.38)];
const WHISKERS = [
  [ROOTS[0], [2.7, 7.0, 13.0], [4.4, 5.9, 13.5]],
  [ROOTS[1], [3.0, 6.7, 12.78], [4.8, 5.5, 13.1]],
  [ROOTS[2], [2.7, 6.6, 12.55], [4.4, 5.5, 12.7]],
].flatMap((w) => [w, w.map(flip)]);

// ---------------------------------------------------------------- туловище, бомбер

const ring = (x, y, rx, ry) => (hypot(x / rx, y / ry) - 1) * min(rx, ry);
const trunk = (x, y, z) => melt(egg(x, y, z, 0, 0.15, 6.9, 2.6, 2.2, 2.3), egg(x, y, z, 0, 0, 8.85, 2.35, 1.85, 1.5), 1.2);
// горловина закрыта и не выше своей коробки: сверху в неё глядит он сам
const shirt = (x, y, z) => max(melt(trunk(x, y, z), cone(x, y, z, [0, 0.1, 8.6], [0, 0.1, 9.1], 1.75, 1.5), 0.5) - 0.05 * exp(-(((z - 6) / 0.8) ** 2)) * sin(atan2(x, y) * 9), 5.0 - z);
const ARM = [[1.1, 0, 9.7], SHOULDER, ELBOW, WRIST], CUFF = add(WRIST, F, -0.55);
const sleeve = (x, y, z) => min(cone(x, y, z, SHOULDER, ELBOW, 1.38, 1.22), melt(cone(x, y, z, ELBOW, CUFF, 1.24, 1.16), cone(x, y, z, CUFF, add(WRIST, F, 0.1), 0.94, 0.92), 0.12));
const fold = (t, at, wide, n, a, k) => exp(-(((t - at) / wide) ** 2)) * sin((t - at) * n + k * cos(a));
/// Полы куртки расходятся: половина ширины просвета на высоте z.
const flap = (z) => 1.0 + 0.55 * ((z - 7.3) / 2.2) ** 2;
const coat = (x, y, z) => trunk(x, y, z) - 0.32 - 0.2 * step(7.4, 5.3, z);
const jacket = (x, y, z) => {
  const a = abs(x);
  let t = coat(x, y, z), s = sleeve(a, y, z);
  if (s < 1) {
    const [, u, c] = along([a, y, z], ARM), turn = atan2(y - c[1], (a - c[0]) * 0.7 + (z - c[2]) * 0.7);
    s -= 0.11 * fold(u, 2, 0.3, 15, turn + 0.6, 1.4) + 0.11 * fold(u, 2.66, 0.17, 30, turn * 2 + 1, 0.9) + 0.06 * fold(u, 1.35, 0.25, 12, turn - 1, 1.6);
  }
  if (t < 1) t -= 0.09 * exp(-(((z - 6.2) / 0.5) ** 2)) * sin(atan2(x, y) * 10 + 2 * sin(atan2(x, y) * 3)) + 0.06 * exp(-(((z - 7.6) / 0.9) ** 2)) * sin(z * 3.4 - a * 2.1 + y * 0.4) * step(0.6, 1.8, a);
  const hem = 5.55 - 0.05 * y;
  t = -melt(-t, z - hem, 0.15);
  // резинка по низу чуть уже
  t = min(t, max(ring(x, y - 0.08, 2.98, 2.66), abs(z - hem) - 0.42) - 0.06);
  // у подола рукав отдельно: поднятая рука не тянет его за собой
  t = melt(t, s, 0.05 + 0.6 * step(6.6, 7.7, z));
  return carve(t, max(a - flap(z), 0.2 - y), 0.14);
};
/// Отложной воротник лежит на куртке: сзади полоса, спереди два острых конца. Край — меньше нуля внутри.
const collarEdge = (x, y, z) => { const a = abs(x), front = step(-0.6, 0.9, y); return max(mix(9.15, 8.95 - 0.36 * (a - 1), front) - z, y > 0 ? flap(z) - 0.12 - a : -9, a - 3.0 + 0.3 * (z - 8.2)); };
const collar = (x, y, z) => {
  const a = abs(x), j = melt(trunk(x, y, z) - 0.32, sleeve(a, y, z), 0.65);
  return max(abs(j - 0.2) - 0.12, collarEdge(x, y, z), z - 10.6, 1.35 - hypot(x, y)) - 0.03;
};

// ---------------------------------------------------------------- ноги, хвост

const PELT = both([
  // «штаны» из шерсти: клочья у колена, дальше тонкая чёрная нога
  ...[0, 1, 2, 3, 4, 5, 6, 7].map((i) => { const a = i / 8 * PI * 2 + 0.3, c = cos(a), s = sin(a), l = 0.8 + 0.3 * sin(i * 5.1); return tuft([1.58 + c * 0.8, 0.35 + s * 0.8, 3.5], [1.62 + c * 1.12, 0.3 + s * 1.12, 2.75], [1.66 + c * (1.22 + 0.12 * l), 0.2 + s * (1.25 + 0.1 * l), 2.15 - 0.45 * l], 0.5); }),
  ...lock([1.9, -0.7, 4.5], [2.5, -1.0, 3.8], [2.7, -1.3, 2.8], 0.52),
  ...lock([2.1, 0.25, 4.4], [2.6, 0.1, 3.7], [2.75, -0.2, 2.7], 0.5),
]);
const leg = (x, y, z) => melt(cone(x, y, z, HIP, [1.6, 0.35, 3.2], 1.5, 1.16), cone(x, y, z, KNEE, [1.7, -0.15, 1.3], 0.86, 0.68), 0.4);
const legs = (x, y, z) => {
  let d = melt(egg(x, y, z, 0, 0, 5.35, 2.4, 2.05, 1.35), melt(leg(x, y, z), leg(-x, y, z), 0.6), 0.6);
  d = tufts(x, y, z, PELT, d, 0.28);
  // верх срезан под курткой: иначе поднятое бедро протыкает подол; спереди, под майкой, повыше
  return max(d, 0.95 - z, z - 5.35 - 0.6 * step(1.5, 0.9, abs(x)) * step(0.2, 1, y));
};
const girth = (t) => { const k = t / 7; return 0.72 + 2.65 * sin(PI * clamp(k * 0.9 + 0.03) ** 1.12) ** 0.95; };
const SPINE = Array.from({ length: 33 }, (_, i) => { const t = i / 32 * 6.5; return { p: curve(TAIL, t), r: min(girth(t), 0.3 + (7 - t) * 1.5) * 0.92 }; });
const BRUSH = [];
for (let i = 0; i < 14; i++) {
  const t = 0.8 + i * 0.43, c = curve(TAIL, t), v = norm(sub(curve(TAIL, t + 0.05), curve(TAIL, t - 0.05))), sx = [1, 0, 0], up = cross(sx, v), r = girth(t), n = 11, tip = step(7, 13.5, i);
  for (let j = 0; j < n; j++) {
    const a = (j + (i % 2) * 0.5 + 0.3 * sin(i * 7.3 + j * 4.1)) / n * 2 * PI, out = add(sx.map((q) => q * cos(a)), up, sin(a)), l = 1.15 + 0.5 * sin(i * 3.7 + j * 5.9), w = 0.62 + 0.22 * sin(i * 2.3 + j * 8.7);
    const low = i < 4 ? 0.9 : 1; // у корня и снизу прилизано
    BRUSH.push(tuft(add(c, out, r * 0.68 * low), add(add(c, out, r * low * mix(0.98, 0.8, tip)), v, mix(0.95, 1.2, tip) * l), add(add(c, out, r * low * mix(1.24, 0.5, tip)), v, mix(2.1, 2.2, tip) * l), w * (0.55 + r * 0.17)));
  }
}
BRUSH.push(tuft(curve(TAIL, 5.2), curve(TAIL, 6.3), add(TAIL[7], [0.1, 2.5, 2.1]), 1.8, 0.02, SPIKE), tuft(add(curve(TAIL, 5.8), [0.8, 0, 0]), add(curve(TAIL, 6.4), [0.9, 0, 0]), add(TAIL[7], [0.7, 0.6, 0.2]), 0.9), tuft(add(curve(TAIL, 5.8), [-0.8, 0, 0]), add(curve(TAIL, 6.4), [-0.9, 0, 0]), add(TAIL[7], [-0.75, 0.9, -0.2]), 0.9));
const tail = (x, y, z) => {
  let d = 1e9;
  for (let i = 0; i < 32; i++) d = min(d, cone(x, y, z, SPINE[i].p, SPINE[i + 1].p, SPINE[i].r, SPINE[i + 1].r));
  return tufts(x, y, z, BRUSH, d, 0.4);
};
/// Манишка: светлые клочья с горла поверх майки.
const RUFF = [
  tuft([0.0, 0.9, 10.2], [0.1, 1.9, 9.2], [0.0, 2.3, 7.7], 0.95),
  tuft([0.7, 0.8, 10.2], [0.75, 1.75, 9.3], [0.62, 2.15, 8.2], 0.8), tuft([-0.7, 0.8, 10.2], [-0.8, 1.75, 9.3], [-0.75, 2.15, 8.3], 0.8),
  tuft([1.2, 0.6, 10.2], [1.35, 1.4, 9.5], [1.3, 1.8, 8.7], 0.7), tuft([-1.2, 0.6, 10.2], [-1.35, 1.4, 9.5], [-1.35, 1.8, 8.8], 0.7),
];
const ruff = (x, y, z) => tufts(x, y, z, RUFF, cone(x, y, z, [0, 0.2, 9.8], [0, 0.3, 10.4], 1.4, 1.4), 0.4);
const CLAWS = FEET.claws(0.9, 0.15).concat(HAND.claws(0.9, 0.13));

// ---------------------------------------------------------------- привязка к костям

const spineW = (p, k = 1) => chain(p, ['hips', 'spine', 'chest'], [[0, 0, 6.0], [0, 0, 7.6]], [[0, 0, 1], [0, 0, 1]], [0.8, 0.9]).map(([n, w]) => [n, w * k]);
const jacketW = (p) => {
  const q = [abs(p[0]), p[1], p[2]], s = side(p), out = norm(sub(ELBOW, SHOULDER));
  // у подола граница рука — тело резкая: иначе рука поднимает бок куртки и открывает срез
  const w = mix(0.1, 0.75, step(5.9, 7.1, p[2])), k = step(-w, w, coat(...q) - sleeve(...q)) * step(-1.1, 0.9, dot(sub(q, SHOULDER), out));
  // подол идёт за бедром
  const up = 0.6 * step(6.1, 4.9, p[2]) * step(0.2, 1.6, q[0]);
  return spineW(p, (1 - k) * (1 - up)).concat([['thigh' + s, (1 - k) * up]], chain(q, ['arm' + s, 'fore' + s], [ELBOW], [bend(SHOULDER, ELBOW, WRIST)], [0.7]).map(([n, w]) => [n, w * k]));
};
const legsW = (p) => {
  const q = [abs(p[0]), p[1], p[2]], right = step(-0.6, 0.6, p[0]), k = step(5.6, 3.7, p[2] - 0.12 * q[0]);
  const c = chain(q, ['thigh', 'shin'], [KNEE], [bend(HIP, KNEE, ANKLE)], [0.8]);
  return [['hips', 1 - k], ...c.flatMap(([n, w]) => [[n + 'R', w * k * right], [n + 'L', w * k * (1 - right)]])];
};
/// Веса хвоста — по месту вдоль него: конец загнут, и плоскости раздела его бы путали.
const tailW = (p) => { const t = TAILS.at(p), out = []; let left = 1; ['hips', 'tail0', 'tail1', 'tail2', 'tail3', 'tail4', 'tail5'].forEach((n, i) => { const s = step(i - (i ? 0.55 : 0.1), i + 0.55, t); out.push([n, left * (1 - s)]); left *= s; }); return [...out, ['tail6', left]]; };
const headW = (p) => {
  const a = abs(p[0]), up = dot(sub([a, p[1], p[2]], EAR), earAxis);
  const e = step(0.1, 1.6, up) * step(1.2, 0.2, max(ear(a, p[1], p[2])[0], 0));
  const n = step(10.9, 9.9, p[2]) * step(2.6, 1.9, hypot(p[0], p[1]));
  return [['ear' + side(p), e], ['neck', n * (1 - e)], ['head', (1 - n) * (1 - e)]];
};
const ruffW = (p) => { const k = step(8.6, 10.2, p[2]); return [['chest', 1 - k], ['neck', k]]; };

// ---------------------------------------------------------------- направление меха

const nearest = (list, p, near, v) => { for (const s of list) for (let i = 0; i < 4; i++) { const d = cone(...p, s.p[i], s.p[i + 1], s.w[i], s.w[i + 1]); if (d < near) { near = d; v = norm(sub(s.p[i + 1], s.p[i])); } } return v; };
const headFlow = (p) => {
  const a = [abs(p[0]), p[1], p[2]];
  let v = norm(add(sub(p, [0, 9.4, 12.6]), [0, -2.5, 0]));
  if (ear(...a)[0] < 0.3 && dot(sub(a, EAR), earAxis) > 0.4) v = [Math.sign(p[0]) * earAxis[0], earAxis[1], earAxis[2]];
  return nearest(CREST.concat(CHEEKS, EAR_IN, NAPE), p, 0.3, v);
};

// ---------------------------------------------------------------- части

const M = { FUR: 0, TAIL: 1, PAW: 2, FOOT: 3, JACKET: 4, SHIRT: 5, LEGS: 6, RUFF: 7, COLLAR: 8 };
const PARTS = [
  { name: 'голова', mat: M.FUR, head: true, sdf: headIn, lo: [-7.9, -6.8, 8.4], hi: [7.9, 9.3, 22.4], cell: 0.165, bones: headW, flow: headFlow, aux: (p) => { const a = abs(p[0]), [b, h] = ear(a, p[1], p[2]), up = dot(sub([a, p[1], p[2]], EAR), earAxis); return tufts(...p, EAR_IN, 1e9, 0.01) < 0.08 ? [1, -1] : [b < 0.3 && up > 0 ? -h : -1, b < 0.35 ? up / earLen : 0]; } },
  { name: 'нос', mat: MAT.NOSE, head: true, sdf: nose, lo: [-1.3, 6.8, 11.7], hi: [1.3, 9.0, 13.9], cell: 0.11, bones: only('head') },
  { name: 'глаза', mat: MAT.EYE, head: true, sdf: eyes, lo: [-3.5, 0.9, 12.1], hi: [3.5, 4.3, 15.5], cell: 0.26, bones: only('head') },
  { name: 'зубы', mat: MAT.TEETH, head: true, sdf: teeth, lo: [-0.2, 2, 10.6], hi: [3.2, 9, 13.4], cell: 0.1, bones: only('head') },
  { name: 'усы', mat: MAT.WHISKER, head: true, thin: true, tiny: true, mesh: () => hairs(WHISKERS, 0.045), bones: only('head') },
  { name: 'куртка', mat: M.JACKET, sdf: jacket, lo: [-7.8, -3.4, 4.8], hi: [7.8, 3.6, 11.4], cell: 0.165, bones: jacketW, aux: (p) => stripe(p, ARM, [0.7, 0, 0.7]) },
  { name: 'воротник', mat: M.COLLAR, head: true, sdf: collar, lo: [-3.6, -3, 7.8], hi: [3.6, 3.2, 10.9], cell: 0.12, bones: jacketW, aux: (p) => [collarEdge(...p), 0] },
  { name: 'майка', mat: M.SHIRT, sdf: shirt, lo: [-3, -2.6, 4.8], hi: [3, 2.8, 10.8], cell: 0.2, bones: (p) => spineW(p) },
  { name: 'манишка', mat: M.RUFF, head: true, sdf: ruff, lo: [-2.6, -1.8, 7.1], hi: [2.6, 3.2, 12.3], cell: 0.15, bones: ruffW, flow: (p) => nearest(RUFF, p, 0.5, [0, 0.1, -1]) },
  { name: 'ноги', mat: M.LEGS, sdf: legs, lo: [-4.1, -3, 0.7], hi: [4.1, 3, 7.0], cell: 0.165, bones: legsW, flow: (p) => nearest(PELT, p, 0.25, [0, -0.15, -1]) },
  { name: 'кисть', mat: M.PAW, sdf: HAND.sdf, lo: [4.6, -2.2, 1.0], hi: [9.2, 2.9, 6.0], cell: 0.125, bones: HAND.bones, twin: true, flow: () => F, aux: HAND.local },
  { name: 'ступня', mat: M.FOOT, sdf: FEET.sdf, lo: [0.2, -2, -0.3], hi: [3.3, 3.6, 2.8], cell: 0.135, bones: FEET.bones, twin: true, flow: () => [0, 1, 0] },
  { name: 'когти', mat: MAT.CLAW, tiny: true, sdf: (x, y, z) => tufts(x, y, z, CLAWS, 1e9, 0.01), lo: [0.4, -1.6, 0], hi: [9.4, 4, 4.4], cell: 0.085, bones: (p) => (p[2] < 1 && p[1] > 2 && p[0] < 3.2 ? [['toeR', 1]] : HAND.bones(p)), twin: true },
  { name: 'хвост', mat: M.TAIL, sdf: tail, lo: [-4.9, -15.3, 0.6], hi: [4.9, -0.7, 18.6], cell: 0.215, bones: tailW, flow: (p) => nearest(BRUSH, p, 0.02, TAILS.flow(p)), aux: (p) => [TAILS.at(p), 0] },
  ...PISTOL,
];

// ---------------------------------------------------------------- краска

const v3 = (p) => `vec3(${p.map((c) => c.toFixed(3))})`, f3 = (x) => x.toFixed(3);
const glsl = {
  common: `
const vec3 EYE=${v3(EYE)},WRIST=${v3(WRIST)},HF=${v3(HAND.F)},HN=${v3(HAND.N)},HS=${v3(HAND.S)};const float HK=${f3(HAND.size)};
float around(vec3 p){return atan(p.x,max(p.y-${f3(JAW)},.05));}
float smile(vec3 p){float a=around(p);return p.z-dot(${v3(SMILE)},vec3(1.,a,a*a));}
float lip(vec3 p){float t=(around(p)-${f3(GRIN[0])})/${f3(GRIN[1] - GRIN[0])};return abs(smile(p))-(t<0.||t>1.?-.03:${f3(GAPE)}*pow(max(sin(PI*pow(t,1.35)),0.),.8)-.03);}
float slit(vec2 e){return max(max(e.y-.34-.42*e.x+.1*e.x*e.x,-e.y-.74+.2*e.x+.26*e.x*e.x),max(e.x-1.42+.3*(e.y-.45)*(e.y-.45),-e.x-1.35));}
`,
  furry: [0, 1, 6, 7],
  pen: `float pen(vec3 r,int m,float w){if(m==2||m==3)w*=.85;
 if(m==0){w*=ss(1.8,2.4,length(vec3(abs(r.x),r.yz)-EYE));if(r.y>2.2&&r.z<13.4&&r.x>-.1&&around(r)<1.2)w*=ss(.3,.8,lip(r));if(r.z>15.4&&r.y>.1&&abs(r.x)>1.3&&abs(r.x)<4.4)w*=.35;}
 return w;}`,
  paint: `
const int RED=0xd2501f,RUST=0xa8361a,CREAM=0xf6e7cd,SOOT=0x2a2020;
void head(){coat(12.,4.5);
 vec3 p=q;float x=abs(p.x),a=atan(x,p.y+1.),e=(h-.5);
 c=mix(C(RED),C(0xdf6a2a),ss(.4,.75,n1)*.6);c=mix(c,C(RUST),ss(15.2,17.5,p.z)*.45+ss(1.5,2.3,a)*.35);
 // светлое: от носа под глазом к щекам, рваным краем
 float z=p.z+e*.9*ss(.25,.9,a);
 float bot=12.72;bot=mix(bot,12.62,ss(.05,.25,a));bot=mix(bot,12.5,ss(.3,.6,a));bot=mix(bot,13.35,ss(.75,1.2,a));bot=mix(bot,12.3,ss(1.45,1.95,a));bot=mix(bot,9.,ss(2.1,2.6,a));
  float low=1.-cut(z-bot);c=mix(c,C(CREAM),low);
 c=mix(c,C(0xe6cfae),low*ss(1.1,1.7,a)*.7*cut(e-.02));
 // уши: чёрные концы, внутри кремовый пух и тёмный край
 float in_=cut(aux.x+.1+e*.14),up=aux.y;
 c=mix(c,C(SOOT),cut(up-.62+e*.34)*step(.02,up));
 c=mix(c,mix(C(0x3a2622),C(CREAM),cut(.68-up+e*.3)),up<-.5?cut(p.z-16.0+.35*x*.3+e*1.1):in_);
 c=mix(c,C(0x3a2622),ss(-.36,-.16,aux.x)*(1.-in_)*step(-.98,aux.x));
 // бровь — чёрный росчерк, над ней блик
 vec2 k=vec2(x-EYE.x,p.z-EYE.z);float near=length(vec3(x,p.yz)-EYE);
 float br=k.y-.98-.46*k.x+.13*k.x*k.x,bw=.3*ss(-1.6,-.6,k.x)*(1.-ss(.6,2.1,k.x))+.02;
 float brow=(1.-cut(abs(br)-bw+e*.12))*step(-1.55,k.x)*step(k.x,2.1)*step(1.5,p.y);
 // кромка глаза и стрелка наружу
 float s=slit(k),rimL=1.-cut(s-.11-.1*ss(-.6,1.6,k.x)*step(0.,k.y+.1));
 float wing=(1.-cut(abs(k.y-.86-.62*(k.x-1.35))-.17*(1.-ss(1.2,2.5,k.x))))*step(1.1,k.x)*step(k.x,2.5)*step(.5,p.y);
 float front=step(EYE.y-.6,p.y)*(1.-ss(1.95,2.05,near));
 // верхнее веко рыжее темнее
 c=mix(c,C(RUST),(1.-ss(.5,.95,s))*step(.0,k.y)*front*step(-1.3,k.x)*.8);
 // рот
 if(p.y>2.2&&p.z<13.6){float w=around(p);ink=max(ink,line(smile(p),.07)*step(-1.12,w)*step(w,${f3(GRIN[1])}+.1));
  if(w>${f3(GRIN[0])}&&w<${f3(GRIN[1])}+.05)ink=max(ink,1.-ss(.07,.12,lip(p)));
  ink=max(ink,line(p.x,.05)*step(6.6,p.y)*step(smile(p),.9)*step(0.,smile(p)));}
 vec3 roots[3]=vec3[3](${ROOTS.map(v3)});for(int i=0;i<3;i++)c=mix(c,INK,1.-ss(.08,.12,length(vec3(x,p.yz)-roots[i])));
 strands();float lash=max(brow,max(rimL*front,wing));c=mix(c,INK,lash*.8);ink=max(ink,lash*.98);
 rimK=ss(1.9,2.7,near)*mix(.25,1.,ss(3.2,.8,p.y));rimT=.1;fold=vec2(.2,.46);foldH=0.;foldK=mix(1.,.45,step(.5,aux.x));}
/// Бомбер: синий, кант и отложной воротник кремовые, манжеты и пояс в полоску.
void bomber(){
 float s=aux.x,t=aux.y,x=abs(q.x),hem=q.z-5.55+.05*q.y,open_=1.+.55*pow((q.z-7.3)/2.2,2.);
 vec3 cream=C(0xf3e3c4)*(.86+.18*n1);
 c=C(0x2c5a94)*(.84+.3*n1)*(.92+.16*n2); bool cuff=t>2.72&&x>4.6,band=hem<.4&&x<3.4;
 float rib=0.;
 if(cuff){float k=t-2.72;c=mix(cream,C(0x2c5a94),step(.085,k)*step(k,.16));ink=max(ink,line(k,.012));ink=max(ink,max(line(k-.085,.008),line(k-.16,.008)));rib=line(fract(s*3.6)-.5,.1)*.55;}
 else if(band){c=mix(cream,C(0x2c5a94),step(-.1,hem)*step(hem,.16));ink=max(ink,line(hem-.4,.045));ink=max(ink,max(line(hem+.1,.025),line(hem-.16,.025)));rib=line(fract(atan(q.x,q.y)*8.)-.5,.12)*.5;}
 // кант по полам
 float edge=x-open_;
 if(!cuff&&q.y>.3&&edge<1.){c=mix(c,cream,1.-cut(edge-.3));ink=max(ink,line(edge-.3,.045));
  // карман
  vec2 d=vec2(x-2.0,q.z-6.75);float l=dot(d,normalize(vec2(-.45,1.))),w=dot(d,normalize(vec2(1.,.45)));float in2=step(abs(l),.62)*step(.3,q.y);c=mix(c,cream,line(w,.07)*in2);ink=max(ink,line(w+.12,.045)*in2);}
 // строчка по пройме
 ink=max(ink,line(t-.92,.012)*step(1.6,x)*step(6.,q.z)*.7);
 ink=max(ink,rib);ridge=1.3;rimK=.55;}
bool paint(){
 if(mat==0)head();
 else if(mat==1){coat(8.,3.4); // хвост: белый конец рваной кромкой, у корня сажа
  float e=h-.5,t=aux.x+e*.95+.3*(noise(q*1.3)-.5);
  float s2=hair(q*vec3(1.,1.,1.)+3.,f,1.9);c=mix(C(0xd0501f),C(0xe4742f),ss(.5,.72,s2)*.8);c=mix(c,C(RUST),ss(.42,.26,s2)*.6+ss(2.6,1.2,t)*.4);
  c=mix(c,C(0x32221f),1.-ss(.7,1.05,t));
  c=mix(c,mix(C(0xf6e8d0),C(0xdcc6a6),ss(.4,.25,s2)*.7),cut(t-4.5));
  strands();rimK=.6;fold=vec2(.3,.62);foldK=.45;foldH=0.;}
 else if(mat==2){coat(12.,5.);soft=.3; // чёрные перчатки
  c=mix(C(0x4a3b37),C(0x2b2322),ss(1.0,3.0,aux.x+(h-.5)*.5));c*=mix(.72,1.2,ss(.2,.8,h));
  vec3 w=vec3(abs(q.x),q.yz)-WRIST,k=vec3(dot(w,HF),dot(w,HN),dot(w,HS))/HK;
  float pad=length((k.xz-vec2(1.,-.05))*vec2(1.05,.95))-.66;pad=min(pad,length((k.xz-vec2(2.75,.92))*vec2(.8,1.))-.3);pad=min(pad,length((k.xz-vec2(3.,0.))*vec2(.8,1.))-.32);pad=min(pad,length((k.xz-vec2(2.6,-.93))*vec2(.8,1.))-.29);pad=min(pad,length((k.xz-vec2(1.55,1.75))*vec2(1.,1.))-.33);
  float under=step(.3,k.y);c=mix(c,C(0x8d6a63)*(.8+.35*n1),(1.-cut(pad))*under);ink=max(ink,line(pad,.035)*under*.8);fold=vec2(.1,.26);foldH=0.;rimK=1.2;}
 else if(mat==3){coat(12.,5.);soft=.3;
  c=mix(C(0x2f2625),C(0x54433e),ss(.4,2.6,q.y))*mix(.74,1.18,ss(.2,.8,h));c=mix(c,C(0x8a6a62),ss(.12,.04,q.z));rimK=1.2;}
 else if(mat==4)bomber();
 else if(mat==8){float e=aux.x;c=mix(C(0x2c5a94)*(.84+.3*n1),C(0xf3e3c4)*(.86+.18*n1),cut(e+.26));ink=max(ink,line(e+.26,.03));ridge=1.3;rimK=.55;}
 else if(mat==5){c=C(0xf4e9d6)*(.9+.12*n1)*(.96+.06*n2);ridge=1.2;rimK=.4;
  ao=mix(ao,.9,ss(8.3,8.9,q.z)); // верх майки виден только его глазами
  ink=max(ink,line(q.z-5.3,.04)*.8);}
 else if(mat==6){coat(11.,4.);float e=h-.5; // рыжие «штаны», ниже чёрные чулки
  c=mix(C(0xcf5220),C(0xdf6c2b),ss(.45,.8,n1)*.6);c=mix(c,C(RUST),ss(.8,-.8,q.y)*.35);
  c=mix(c,C(0x2c2423),1.-cut(q.z-2.35-e*1.1-.25*sin(atan(q.y,abs(q.x)-1.6)*5.)));strands();fold=vec2(.22,.5);foldH=0.;rimK=.45;}
 else if(mat==7){coat(11.,4.5);c=mix(C(CREAM),C(0xe4cba6),ss(.55,.8,n1)*.5);strands();rimT=.1;rimK=.6;fold=vec2(.24,.5);foldH=0.;}
 else if(mat==20){vec2 k=vec2(abs(q.x)-EYE.x,0.);eye(EYE,.34+.42*k.x-.1*k.x*k.x,-.86+.2*k.x+.2*k.x*k.x,.54,0.,C(0xf7cf3f),C(0xc98a1c),C(0xb5411c));
  // лисий зрачок — щелью
  float sx=sign(q.x);vec3 d=normalize(q-vec3(EYE.x*sx,EYE.yz)),g=normalize(vec3(uGaze.x+sx*.1,1.,uGaze.y-.12)),l=normalize(g+vec3(.2,0.,.17));
  float lid=mix(.46+.42*k.x-.1*k.x*k.x,-.86+.2*k.x+.2*k.x*k.x,uGaze.z);
  if(q.z-EYE.z<lid-.07){c=mix(c,INK,1.-cut(length(vec2((d-g).x*2.5,(d-g).z))-.36));c=mix(c,vec3(1.),1.-cut(acos(clamp(dot(d,l),-1.,1.))-.1));}
  ink=cut(slit(vec2(k.x,q.z-EYE.z))+.07);}
 else if(mat==21){plain();float w=around(q);ink=max(ink,max(line(abs(fract(w*7.6)-.5)-.5,.05),ss(-.075,-.03,lip(q))));}
 else return false;
 return true;}`,
};
export default {
  key: 'lisa', name: 'Фифа', alt: 'Лиса Фифа', rig, parts: PARTS, glsl,
  page: {
    mid: 9.6, face: 14.0, pace: { walk: { cycle: 1.16, reach: 4.0, stance: 0.6 } },
    moves: {
      /// Вес на правом бедре, левая лапа на поясе; изредка разглядывает когти.
      idle(t) {
        const b = sin(t * 2.1), s = sin(t * 0.7), k = step(0.55, 0.8, sin(t * 0.5 - 1.2)), g = step(0.3, 0.5, sin(t * 0.43 + 1)) * (1 - k);
        return pose({
          hz: -0.42 + b * 0.05, hx: 0.42 + s * 0.08, hr: 0.1, hw: -0.12, hp: -0.03, sp: -0.05 + b * 0.02, sr: -0.17 - s * 0.02, sw: 0.1, gp: 0.03 + b * 0.012 - k * 0.2, gr: 0.09 - k * 0.12, gw: 0.04 + g * 0.35 - k * 0.28, ex: g * 0.35 - k * 0.3, ez: -k * 0.25, er: 0.02 * b,
          FRx: 1.75, FRy: -0.2, FRw: 0.22, FRk: 0.35, FLx: 2.7, FLy: 1.35, FLa: -0.4, FLw: 0.45, FLk: 0.7,
          ALx: 2.35, ALy: 0.9, ALz: -3.0 + b * 0.05, pLx: 1, pLy: -0.6, pLz: 0.1, uL: 1, fLx: -0.35, fLy: 0.7, fLz: -0.6, nLx: -0.85, nLy: -0.3, nLz: 0.1, cL: 0.72,
          ARx: mix(2.5, 0.35, k), ARy: mix(1.1, 3.6, k), ARz: mix(-3.5, -0.35, k) + b * 0.08, pRx: 1, pRy: -0.8, pRz: -0.6, cR: mix(0.5, 0.35, k), wR: 0.15, uR: k, fRx: -0.35, fRy: 0.1, fRz: 1, nRx: -0.2, nRy: -1, nRz: 0.1,
          tw: 1, lid: 0.12,
        });
      },
      /// На цыпочках: пятки не касаются земли, лапы перед грудью, кисти свисают.
      walk(ph) {
        const a = ph * TAU, c = cos(a), s = sin(a), c2 = cos(2 * a - 0.9), o = {
          hz: -0.62 - c2 * 0.12, hx: s * 0.3, hr: s * 0.12, hw: c * 0.2, hp: -0.12, sp: -0.16 + c2 * 0.02, sr: -s * 0.17, sw: -c * 0.26, gp: 0.03 + c2 * 0.03, gr: s * 0.06, gw: sin(a * 0.5) * 0.12, er: 0.12 + c2 * 0.05, tw: 1, lid: 0.14, ex: sin(a * 0.5) * 0.25,
          ARx: 0.55, ARy: 3.2 - c * 0.7, ARz: 0.35 + s * 0.4, ALx: 0.55, ALy: 3.2 + c * 0.7, ALz: 0.35 - s * 0.4, pRy: -0.5, pRz: -0.9, pLy: -0.5, pLz: -0.9,
          uR: 1, uL: 1, fRx: -0.1, fRy: 0.7, fRz: -0.7, nRx: 0, nRy: -0.7, nRz: -0.7, fLx: -0.1, fLy: 0.7, fLz: -0.7, nLx: 0, nLy: -0.7, nLz: -0.7, cR: 0.32, cL: 0.32,
        };
        legs(o, ph, [[0, 2.0, 0, -0.38], [0.09, 1.4, 0, -0.5], [0.35, -0.33, 0, -0.55], [0.48, -1.2, 0, -0.66], [0.6, -2.0, 0.05, -0.95], [0.7, -1.6, 1.0, -1.15], [0.82, 0.5, 1.6, -0.75], [0.93, 2.0, 0.7, -0.4]], 1.15, 0.12, 0.3);
        return pose(o);
      },
    },
    own(q, p, gun, a) { if (a.shot?.name !== 'push') { q.uR = p.uR * a.move; q.uL = p.uL * a.move; } return q; },
    /// Хвост догоняет шаг волной от корня к кончику.
    drive(put, { Q, B, p, d, actor: a }) {
      const { REL, UP } = a.rig, k = a.move * (1 - a.sit * 0.5);
      REL.forEach((bent, i) => {
        const n = B['tail' + i], lag = i * 0.55, side = sin(a.t * 1.7 - lag) * (0.05 + i * 0.012) * (1 - k * 0.7) * p.tw + sin(a.ph * TAU - 0.9 - lag) * (0.1 + 0.018 * i) * k * (1 - a.fast * 0.45), up = sin(a.ph * 2 * TAU - 0.5 - i * 0.65) * 0.05 * k + sin(a.t * 1.2 - i * 0.6) * 0.022;
        put(n, qmul(Q[UP[n]], euler((i ? -p.tc + bent * p.tu : -p.tp) + up + d.tail[i][0] * 1.15, 0, side + d.tail[i][1] * 1.15)));
      });
    },
  },
};
