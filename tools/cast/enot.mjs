// Шнырь — енот с теплотрассы: маска, полосатый хвост, косынка, спортивный костюм с лампасами. Образец для остальных чушпанов.
import { min, max, abs, hypot, sin, cos, exp, atan2, PI, clamp, mix, step, add, sub, dot, cross, norm, melt, carve, armpit, egg, cone, tuft, tufts, shag, SPIKE, blade, box, flip, side, only, bend, chain, along, curve, stripe, hairs, skeleton, paws, feet, TOES, tails, PISTOL, MAT } from './kit.mjs';

// ---------------------------------------------------------------- суставы

const NECK = [0, 0.1, 10.7];
const SHOULDER = [2.55, 0, 8.75], ELBOW = [4.75, -0.25, 6.6], WRIST = [6.65, 0.2, 4.7];
const HIP = [1.5, 0, 5.5], KNEE = [1.85, 0.35, 3.2], ANKLE = [1.95, -0.15, 0.95], BALL = [1.95, 1.4, 0.42];
const EAR = [3.0, -0.5, 16.0], EAR_TIP = [5.6, -0.9, 20.3];
const TAIL = [[0, -1.9, 5.3], [0, -4.0, 4.7], [0, -6.2, 5.3], [0, -7.9, 7.1], [0, -8.8, 9.4], [0, -8.9, 11.8], [0, -8.2, 14.0], [0, -6.9, 15.6]];
const KNOT = [-2.05, -1.35, 10.15];
const ENDS = [[KNOT, [-3.5, -2.5, 10.5], [-5.2, -3.7, 9.9]], [KNOT, [-3.0, -2.7, 9.2], [-4.3, -4.2, 8.1]]];
const HAND = paws({ elbow: ELBOW, wrist: WRIST }), FEET = feet({ ankle: ANKLE, ball: BALL }), TAILS = tails(TAIL);
const { F } = HAND;
/// Ноги длиннее вылепленных: от щиколотки до бедра растянуто, всё выше поднято. Краска знает место до растяжки.
const rig = skeleton({
  at: { hips: [0, 0, 5.6], spine: [0, 0, 6.6], chest: [0, 0, 7.9], neck: [0, -0.1, 9.8], head: NECK, ear: EAR, shoulder: SHOULDER, elbow: ELBOW, wrist: WRIST, hip: HIP, knee: KNEE, ankle: ANKLE, ball: BALL },
  hand: HAND, tail: TAIL, dangles: ENDS.map((pts) => ({ parent: 'chest', pts })), legs: { low: 1.2, high: 5.4, lift: 1.0 }, heel: [1.95, -1.5, 0],
});

// ---------------------------------------------------------------- голова

const EYE = [1.98, 2.95, 13.7], EYE_R = 1.68;
/// Основание клока прячется в голову, иначе торчит кружком.
const root_ = (a) => add([0, 0.1, 13.4], sub(a, [0, 0.1, 13.4]), 0.78);
const each = (list) => list.flatMap(([a, b, c, r]) => [tuft(a, b, c, r), tuft(flip(a), flip(b), flip(c), r)]);
/// Каждый клок щеки — пучок: главный и два помельче, вразлёт.
const bunch = (list) => list.flatMap(([a, b, c, r], i) => {
  const len = hypot(...sub(c, a)), out = norm(cross(sub(c, a), [0.3, 1, 0.2])), k = (n) => 0.8 + 0.4 * sin(i * 5.1 + n * 2.7);
  const one = (s, l, w) => [a, b, c].map((p, j) => add(add(a, sub(p, a), j ? l : 1), out, s * len * [0.1, 0.22, 0.36][j])).concat(w * r);
  return [[a, b, c, r * 0.92], one(k(1), 0.72, 0.62), one(-k(2), 0.66, 0.58)];
}).flatMap(([a, b, c, r]) => [tuft(a, b, c, r, 0.03, SPIKE), tuft(flip(a), flip(b), flip(c), r, 0.03, SPIKE)]);
const CHEEKS = bunch([
  [[3.6, 0.9, 14.7], [5.3, -0.1, 14.85], [6.9, -1.7, 14.9], 1.0],
  [[3.8, 0.9, 13.3], [5.8, 0.1, 13.1], [7.5, -1.4, 12.6], 1.2],
  [[3.6, 1.0, 11.9], [5.4, 0.5, 11.4], [6.9, -0.7, 10.5], 1.1],
  [[2.8, 1.4, 10.9], [4.1, 1.2, 10.2], [5.2, 0.4, 9.3], 0.85],
].map(([a, b, c, r]) => [root_(a), b, c, r]));
const CREST = [
  [[0.1, 2.0, 17.0], [0.5, 2.1, 18.7], [0.1, 0.9, 20.6], 1.05], [[0.6, 1.7, 17.0], [1.1, 1.8, 18.2], [1.2, 1.0, 19.3], 0.6],
  [[1.1, 1.0, 17.0], [1.9, 0.7, 18.4], [2.4, -0.9, 19.9], 0.95], [[-0.5, 1.8, 17.0], [-0.8, 1.8, 18.0], [-1.1, 0.8, 19.0], 0.6],
  [[-1.0, 0.9, 17.0], [-1.7, 0.5, 18.6], [-2.0, -1.2, 20.3], 1.0], [[0.1, -0.4, 17.2], [0.2, -1.2, 18.9], [0.4, -3.3, 20.2], 1.05],
  [[1.0, -1.6, 16.9], [1.3, -2.9, 17.9], [1.4, -5.0, 18.6], 0.95], [[-1.0, -1.7, 16.9], [-1.3, -3.1, 18.1], [-1.6, -5.2, 18.9], 0.95],
].map(([a, b, c, r]) => tuft(a, b, c, r, 0.03, SPIKE));
const EAR_IN = each([
  [[2.6, 0.45, 16.4], [3.0, 1.05, 17.3], [3.3, 0.95, 18.3], 0.42],
  [[3.2, 0.5, 16.1], [3.8, 1.0, 16.8], [4.2, 0.9, 17.6], 0.4],
]);

const earAxis = norm(sub(EAR_TIP, EAR)), earLen = hypot(...sub(EAR_TIP, EAR));
const earN = norm(sub([0.42, 0.9, 0], earAxis.map((c) => c * dot([0.42, 0.9, 0], earAxis)))), earS = cross(earAxis, earN);
/// Ухо: лепесток, вогнутый спереди. Возвращает [тело, выемка].
const ear = (x, y, z) => {
  const p = [x - EAR[0], y - EAR[1], z - EAR[2]], t = dot(p, earAxis), s = dot(p, earS), n = dot(p, earN) - 0.13 * s * s;
  const at = (r0, r1, shift, thick, from) => {
    const h = clamp((t - from) / (earLen - from - r1)), r = mix(r0, r1, h) + 0.42 * sin(PI * h) * r0 / 1.7;
    return (hypot(t - from - h * (earLen - from - r1), s, (n - shift * r / r0) * thick) - r) / 1.35;
  };
  return [at(1.95, 0.42, 0, 2.0, 0), at(1.42, 0.24, 0.66, 1.75, 0.55)];
};

const bare = (x, y, z) => melt(egg(x, y, z, 0, 0.1, 13.8, 4.75, 4.3, 3.9), egg(abs(x), y, z, 2.6, 1.1, 12.1, 2.5, 2.6, 2.2), 1.4);
/// Затылок: пряди черепицей от макушки к шее.
const NAPE = shag(bare, { mid: [0, 0.1, 13.4], from: 0.7, to: 2.7, lift: 0.5, len: 3, keep: (p) => p[1] < -0.9 && ear(abs(p[0]), p[1], p[2])[0] > 0.35 });
/// Рот ведём по углу вокруг морды: по одной ширине он на боку не кончался.
const SMILE = [10.95, 0.08, 1.1], GRIN = [0.03, 1.0], JAW = 2.2;
const round = (x, y) => atan2(x, max(y - JAW, 0.05));
const lip = (x, y, z) => {
  const a = round(x, y), t = (a - GRIN[0]) / (GRIN[1] - GRIN[0]);
  return abs(z - SMILE[0] - SMILE[1] * a - SMILE[2] * a * a) - (t < 0 || t > 1 ? -1 : 0.6 * sin(PI * t ** 1.2) ** 0.8 - 0.03);
};

/// Голова без рта, в размерах до роста.
const skull = (x, y, z) => {
  const a = abs(x);
  let d = egg(x, y, z, 0, 0.1, 13.8, 4.75, 4.3, 3.9);
  d = melt(d, egg(a, y, z, 2.6, 1.1, 12.1, 2.5, 2.6, 2.2), 1.4);
  d = melt(d, cone(a * 0.93, y, z, [0, 3.0, 12.15], [0, 6.2, 12.2], 2.35, 1.2), 1.3);
  d = melt(d, egg(a, y, z, 1.1, 5.0, 11.8, 1.45, 1.75, 1.2), 0.7);
  d = melt(d, egg(x, y, z, 0, 4.3, 10.75, 1.75, 2.1, 0.95), 0.6);
  d = melt(d, cone(x, y, z, [0, 3.9, 13.7], [0, 6.4, 12.95], 0.95, 0.7), 0.9);
  // веки поверх глаза и злые брови
  d = melt(d, hypot(a - EYE[0], y - EYE[1], z - EYE[2]) - EYE_R - 0.2, 0.45);
  d = melt(d, cone(a, y, z, [0.5, 4.75, 13.95], [3.7, 2.75, 15.45], 0.64, 0.22), 0.6);
  d = tufts(x, y, z, CHEEKS, d, 0.5);
  d = tufts(x, y, z, CREST, d, 0.4);
  d = tufts(x, y, z, NAPE, d, 0.22);
  const [body, hole] = ear(a, y, z);
  d = melt(d, carve(body, hole, 0.25), 0.6);
  d = tufts(x, y, z, EAR_IN, d, 0.2);
  // разрез глаза: сверху срезан бровью, к носу ниже
  const ex = a - EYE[0], ez = z - EYE[2];
  const slit = max(ez - 0.36 - 0.5 * ex, -ez - 0.86 + 0.06 * ex, ex - 1.52 + 0.24 * (ez - 0.5) ** 2, hypot(ex, y - EYE[1], ez) - EYE_R - 0.32, EYE[1] - y);
  d = carve(d, slit, 0.12);
  return max(d, EYE_R + 0.01 - hypot(ex, y - EYE[1], ez));
};
const headIn = (x, y, z) => {
  let d = skull(x, y, z);
  if (y > 2 && z < 14 && abs(x) < 3.3 && d > -1.2 && d < 1) d = carve(d, max(lip(x, y, z), -0.62 - d, 2.4 - y), 0.1);
  return melt(d, cone(x, y, z, [0, 0, 9.4], [0, 0.2, 11.5], 1.7, 2.0), 0.5);
};
const teeth = (x, y, z) => { const d = skull(x, y, z); return max(d + 0.2, -d - 0.9, lip(x, y, z) - 0.12, 2.3 - y); };
const nose = (x, y, z) => {
  let d = melt(egg(x, y, z, 0, 7.1, 13.0, 1.12, 0.82, 0.74), egg(x, y, z, 0, 7.15, 12.55, 0.5, 0.62, 0.6), 0.5);
  return carve(d, egg(abs(x), y, z, 0.52, 7.85, 12.78, 0.24, 0.35, 0.17), 0.12);
};
const eyes = (x, y, z) => hypot(abs(x) - EYE[0], y - EYE[1], z - EYE[2]) - EYE_R;
/// Усы: корень на подушечке между носом и губой, дальше в сторону — над ухмылкой и под глазом.
const pad = (x, z) => { let y = 9; while (skull(x, y, z) > 0) y -= 0.02; return [x, y, z]; };
const ROOTS = [pad(1.2, 12.75), pad(1.55, 12.55), pad(1.3, 12.32)];
const WHISKERS = [
  [ROOTS[0], [3.1, 6.7, 13.0], [5.2, 6.0, 13.5]],
  [ROOTS[1], [3.4, 6.3, 12.82], [5.5, 5.4, 13.15]],
  [ROOTS[2], [3.1, 6.1, 12.62], [5.1, 5.3, 12.85]],
].flatMap((w) => [w, w.map(flip)]);
// ---------------------------------------------------------------- костюм

const ARM = [[1.3, 0, 9.75], SHOULDER, ELBOW, WRIST], CUFF = add(WRIST, F, -0.42);
const sleeve = (x, y, z) => min(cone(x, y, z, SHOULDER, ELBOW, 1.5, 1.32), melt(cone(x, y, z, ELBOW, CUFF, 1.34, 1.24), cone(x, y, z, CUFF, add(WRIST, F, 0.12), 1.0, 0.98), 0.12));
const ring = (x, y, rx, ry) => (hypot(x / rx, y / ry) - 1) * min(rx, ry);
const trunk = (x, y, z) => {
  let d = melt(egg(x, y, z, 0, 0.2, 7.0, 3.25, 2.85, 2.25), egg(x, y, z, 0, 0, 8.75, 2.7, 2.2, 1.6), 1.3);
  // подол напуском на резинку
  d = melt(d, hypot(max(ring(x, y - 0.1, 3.5, 2.95) + 0.5, 0), max(abs(z - 6.05) - 0.3, 0)) - 0.5, 0.9);
  return melt(d, hypot(max(ring(x, y - 0.05, 3.42, 2.85) + 0.2, 0), max(abs(z - 4.98) - 0.3, 0)) - 0.2, 0.12);
};
const PIT = armpit({ trunk, arm: sleeve, shoulder: SHOULDER, elbow: ELBOW, wide: 0.75 });
/// Складки: гребни поперёк рукава у локтя и манжеты.
const CROOK = bend(SHOULDER, ELBOW, WRIST);
const fold = (t, at, wide, n, a, k) => exp(-(((t - at) / wide) ** 2)) * sin((t - at) * n + k * cos(a));
const jacket = (x, y, z) => {
  const a = abs(x);
  let t = trunk(x, y, z), s = sleeve(a, y, z);
  if (s < 1) {
    const [, u, c] = along([a, y, z], ARM), turn = atan2(y - c[1], (a - c[0]) * 0.7 + (z - c[2]) * 0.7);
    // у локтя ближняя точка перескакивает с плеча на предплечье — складку меряем сквозной осью, иначе она рвётся
    const e = 2 + dot(sub([a, y, z], ELBOW), CROOK) / 3;
    s -= 0.11 * fold(e, 2, 0.3, 15, turn + 0.6, 1.4) + 0.12 * fold(u, 2.72, 0.17, 30, turn * 2 + 1, 0.9) + 0.06 * fold(u, 1.35, 0.25, 12, turn - 1, 1.6);
  }
  if (t < 1) {
    const turn = atan2(x, y);
    t -= 0.1 * exp(-(((z - 5.95) / 0.5) ** 2)) * sin(turn * 11 + 2 * sin(turn * 3)) + 0.07 * exp(-(((z - 7.3) / 0.9) ** 2)) * sin(z * 3.4 - a * 2.1 + y * 0.4) * step(0.6, 1.8, a);
  }
  // воротник стойкой, спереди распахнут
  const zc = z + 0.13 * y, wall = max(abs(ring(x, y, 2.35 + (zc - 9.5) * 0.42, 2.15 + (zc - 9.5) * 0.4)) - 0.14, abs(zc - 9.75) - 0.85, y * 0.75 - a * 0.62 - 0.35);
  return melt(PIT.slit(melt(t, s, 0.75), x, y, z), wall, 0.22);
};
const leg = (x, y, z) => {
  let d = melt(cone(x, y, z, [1.42, 0, 5.3], KNEE, 1.5, 1.46), cone(x, y, z, KNEE, [1.95, -0.1, 1.55], 1.46, 1.36), 0.3);
  if (d < 1) {
    const turn = atan2(y, x - 1.85);
    d -= 0.1 * exp(-(((z - 1.75) / 0.6) ** 2)) * sin(z * 7 + 1.3 * cos(turn * 2 + 0.7)) + 0.1 * exp(-(((z - 3.3) / 0.7) ** 2)) * sin(z * 5 + 1.6 * cos(turn - 1.3));
  }
  return max(d, 0.85 - z);
};
const pants = (x, y, z) => {
  const d = melt(egg(x, y, z, 0, -0.05, 5.1, 2.5, 1.95, 1.3), melt(leg(x, y, z), leg(-x, y, z), 0.7), 0.6);
  // верх спрятан под куртку и срезан: выше подола штанов нет
  return max(d - 0.06 * exp(-(((z - 4.2) / 0.5) ** 2)) * exp(-((x / 1.6) ** 2)) * sin(abs(x) * 4 + z * 4), z - 5.3);
};

const roll = (x, y, z) => {
  const a = atan2(x, y), r = hypot(x / 2.2, (y - 0.15) / 2.0), zc = z - 10.0 + 0.2 * y;
  return hypot((r - 1) * 2.1, zc * 1.1) - 0.68 - 0.09 * sin(a * 6 + zc * 5);
};
const scarf = (x, y, z) => {
  let d = roll(x, y, z);
  if (y > 0) {
    const t = trunk(x, y, z), a = abs(x);
    const bib = max(abs(t - 0.24) - 0.2 - 0.07 * sin((z * 1.1 + a * 1.25) * 4.2), (a - (z - 6.75) * 0.98) * 0.72, z - 10);
    d = melt(d, bib, 0.4);
  }
  return melt(d, egg(x, y, z, ...KNOT, 0.62, 0.62, 0.55), 0.15);
};
const ends = (x, y, z) => min(...ENDS.map(([a, b, c], i) => melt(blade(x, y, z, a, b, [0.2, -0.3, 1], 0.3, 0.72, 0.15), blade(x, y, z, b, c, [0.2, 0.1 - i * 0.5, 1], 0.72, 0.12, 0.13), 0.25)));
/// Бегунок лежит на куртке, где бы ни был её перед.
const zipY = (() => { let y = 5; while (jacket(0, y, 6.45) > 0) y -= 0.02; return y + 0.06; })();
const puller = (x, y, z) => { const y0 = zipY; return min(box(x, y - y0, z - 6.62, 0.2, 0.16, 0.22, 0.07), max(box(x, y - y0 - 0.1, z - 6.12, 0.17, 0.08, 0.38, 0.07), 0.09 - hypot(x, z - 5.95))); };

// ---------------------------------------------------------------- хвост

const girth = (t) => { const k = t / 7; return 0.75 + 1.75 * sin(PI * clamp(k * 0.93 + 0.04) ** 0.92) ** 0.85 * (1 - 0.12 * k); };
const SPINE = Array.from({ length: 33 }, (_, i) => { const t = i / 32 * 6.55; return { p: curve(TAIL, t), r: min(girth(t), 0.35 + (7 - t) * 1.5) }; });
const BRUSH = [];
for (let i = 0; i < 12; i++) {
  const t = 0.75 + i * 0.5, c = curve(TAIL, t), v = norm(sub(curve(TAIL, t + 0.05), curve(TAIL, t - 0.05))), side = [1, 0, 0], up = cross(side, v), r = girth(t), n = 9;
  for (let j = 0; j < n; j++) {
    const a = (j + (i % 2) * 0.5 + 0.22 * sin(i * 7.3 + j * 4.1)) / n * 2 * PI, out = add(side.map((q) => q * cos(a)), up, sin(a)), l = 1 + 0.25 * sin(i * 3.7 + j * 5.9);
    // к кончику клочья сходятся кисточкой
    const tip = step(8, 11, i);
    BRUSH.push(tuft(add(c, out, r * 0.72), add(add(c, out, r * mix(0.98, 0.8, tip)), v, mix(0.85, 1.1, tip) * l), add(add(c, out, r * mix(1.13, 0.4, tip)), v, mix(1.9, 2.1, tip) * l), 0.74 * (0.6 + r * 0.18)));
  }
}
BRUSH.push(tuft(curve(TAIL, 6), curve(TAIL, 6.6), add(TAIL[7], [0.1, 0.5, 0.7]), 1.1), tuft(add(curve(TAIL, 6.1), [0.7, 0, 0]), add(curve(TAIL, 6.6), [0.8, 0, 0]), add(TAIL[7], [0.8, 0.5, 0.5]), 0.7), tuft(add(curve(TAIL, 6.1), [-0.7, 0, 0]), add(curve(TAIL, 6.6), [-0.8, 0, 0]), add(TAIL[7], [-0.7, 0.6, 0.3]), 0.7));
const tail = (x, y, z) => {
  let d = 1e9;
  for (let i = 0; i < 32; i++) d = min(d, cone(x, y, z, SPINE[i].p, SPINE[i + 1].p, SPINE[i].r, SPINE[i + 1].r));
  return tufts(x, y, z, BRUSH, d, 0.3);
};

const CLAWS = FEET.claws().concat(HAND.claws());

// ---------------------------------------------------------------- привязка к костям

const spineW = (p, k = 1) => chain(p, ['hips', 'spine', 'chest'], [[0, 0, 6.0], [0, 0, 7.6]], [[0, 0, 1], [0, 0, 1]], [0.8, 0.9]).map(([n, w]) => [n, w * k]);

const jacketW = (p) => {
  const q = [abs(p[0]), p[1], p[2]], s = side(p), k = PIT.share(q);
  // подол идёт за бедром, иначе поднятая нога протыкает его
  const up = 0.5 * step(5.9, 4.8, p[2]) * step(0.2, 1.6, q[0]);
  return spineW(p, (1 - k) * (1 - up)).concat([['thigh' + s, (1 - k) * up]], chain(q, ['arm' + s, 'fore' + s], [ELBOW], [bend(SHOULDER, ELBOW, WRIST)], [1.4]).map(([n, w]) => [n, w * k]));
};
const pantsW = (p) => {
  const q = [abs(p[0]), p[1], p[2]], right = step(-0.7, 0.7, p[0]), k = step(6.0, 4.1, p[2] - 0.12 * q[0]);
  const c = chain(q, ['thigh', 'shin'], [KNEE], [bend(HIP, KNEE, ANKLE)], [1.2]);
  return [['hips', 1 - k], ...c.flatMap(([n, w]) => [[n + 'R', w * k * right], [n + 'L', w * k * (1 - right)]])];
};
const headW = (p) => {
  const q = p, a = abs(q[0]), up = dot(sub([a, q[1], q[2]], EAR), earAxis);
  const e = step(0.1, 1.5, up) * step(1.2, 0.2, max(ear(a, q[1], q[2])[0], 0));
  const n = step(10.9, 9.9, p[2]) * step(2.6, 1.9, hypot(p[0], p[1]));
  return [['ear' + side(p), e], ['neck', n * (1 - e)], ['head', (1 - n) * (1 - e)]];
};
const scarfW = (p) => { const k = step(9.0, 10.3, p[2]) * 0.6; return [['chest', 1 - k], ['neck', k]]; };
const endsW = (p) => {
  const i = blade(...p, ...ENDS[0].slice(0, 2), [0, 0, 1], 0.3, 0.7, 0.2) + blade(...p, ENDS[0][1], ENDS[0][2], [0, 0, 1], 0.7, 0.2, 0.2) < blade(...p, ...ENDS[1].slice(0, 2), [0, 0, 1], 0.3, 0.7, 0.2) + blade(...p, ENDS[1][1], ENDS[1][2], [0, 0, 1], 0.7, 0.2, 0.2) ? 0 : 1;
  return chain(p, ['chest', `end${i}a`, `end${i}b`], ENDS[i].slice(0, 2), [norm(sub(ENDS[i][1], ENDS[i][0])), bend(...ENDS[i])], [0.3, 0.6]);
};
// ---------------------------------------------------------------- направление меха и свои координаты материала

const MUZZLE = [0, 8.6, 12.8];
const headFlow = (p) => {
  const q = p, a = [abs(q[0]), q[1], q[2]];
  const e = ear(...a)[0];
  let v = norm(add(sub(p, MUZZLE), [0, -2.5, 0]));
  if (e < 0.35 && dot(sub(a, EAR), earAxis) > 0.4) v = [Math.sign(q[0]) * earAxis[0], earAxis[1], earAxis[2]];
  let near = 0.4;
  for (const s of CREST.concat(CHEEKS, NAPE)) if (hypot(...sub(p, s.mid)) - s.far < near) for (let i = 0; i < 4; i++) { const d = cone(...q, s.p[i], s.p[i + 1], s.w[i], s.w[i + 1]); if (d < near) { near = d; v = norm(sub(s.p[i + 1], s.p[i])); } }
  return v;
};

// ---------------------------------------------------------------- части

const M = { FUR: 0, TAIL: 1, PAW: 2, FOOT: 3, JACKET: 4, PANTS: 5, SCARF: 6 };
/// Расстояние до лампаса без знака: со знаком на внутренней стороне был бы скачок, и лампас рисовался бы там ниткой.
const piping = (...a) => { const [s, t] = stripe(...a); return [abs(s), t]; };
const PARTS = [
  { name: 'голова', mat: M.FUR, head: true, sdf: headIn, lo: [-8, -6.6, 8.7], hi: [8, 8.2, 21], cell: 0.16, bones: headW, flow: headFlow, aux: (p) => { const q = [abs(p[0]), p[1], p[2]], [b, h] = ear(...q), [fb, fh] = ear(...add(q, earN, 0.12)); return [b < 0.3 && dot(sub(q, EAR), earAxis) > 0 && (b < -0.1 || max(fb, -fh) > 0) ? -h : -1, 0]; } },
  { name: 'нос', mat: MAT.NOSE, head: true, sdf: nose, lo: [-1.5, 6, 11.7], hi: [1.5, 8.2, 14], cell: 0.12, bones: only('head') },
  { name: 'глаза', mat: MAT.EYE, head: true, sdf: eyes, lo: [-3.9, 1.2, 11.9], hi: [3.9, 4.9, 15.6], cell: 0.26, bones: only('head') },
  { name: 'зубы', mat: MAT.TEETH, head: true, sdf: teeth, lo: [-0.2, 2, 10], hi: [3.6, 7.8, 13.2], cell: 0.11, bones: only('head') },
  { name: 'усы', mat: MAT.WHISKER, head: true, thin: true, tiny: true, mesh: () => hairs(WHISKERS), bones: only('head') },
  { name: 'куртка', mat: M.JACKET, sdf: jacket, lo: [-8.2, -3.6, 4.4], hi: [8.2, 3.6, 11.2], cell: 0.19, game: 0.5, bones: jacketW, aux: (p) => piping(p, ARM, [0.7, 0, 0.7]) },
  { name: 'штаны', mat: M.PANTS, sdf: pants, lo: [-4, -3, 0.4], hi: [4, 3, 7.2], cell: 0.19, game: 0.5, bones: pantsW, aux: (p) => piping(p, [[2.0, 0, 7], HIP, KNEE, ANKLE], [1, 0, 0]) },
  { name: 'косынка', mat: M.SCARF, head: true, sdf: scarf, lo: [-3.6, -3.2, 6.2], hi: [3.6, 4, 11.4], cell: 0.12, bones: scarfW },
  { name: 'концы косынки', mat: M.SCARF, sdf: ends, lo: [-5.9, -4.9, 7.4], hi: [-1.5, -0.7, 11.5], cell: 0.12, bones: endsW },
  { name: 'молния', mat: MAT.GOLD, sdf: puller, lo: [-0.4, zipY - 0.35, 5.5], hi: [0.4, zipY + 0.4, 7], cell: 0.06, bones: only('spine') },
  { name: 'кисть', mat: M.PAW, sdf: HAND.sdf, lo: [5.2, -2.2, 0.6], hi: [9.8, 2.9, 5.6], cell: 0.13, bones: HAND.bones, twin: true, flow: () => F, aux: HAND.local },
  { name: 'ступня', mat: M.FOOT, sdf: FEET.sdf, lo: [0.3, -2, -0.3], hi: [3.6, 3.7, 2.9], cell: 0.14, bones: FEET.bones, twin: true, flow: () => [0, 1, 0] },
  { name: 'когти', mat: MAT.CLAW, tiny: true, sdf: (x, y, z) => tufts(x, y, z, CLAWS, 1e9, 0.01), lo: [0.6, -1.6, 0], hi: [9.8, 4, 4], cell: 0.09, bones: (p) => (p[2] < 1 && p[1] > 2 && p[0] < 3.4 ? [['toeR', 1]] : HAND.bones(p)), twin: true },
  { name: 'хвост', mat: M.TAIL, sdf: tail, lo: [-3.6, -12.2, 1.6], hi: [3.6, -0.9, 17.6], cell: 0.2, bones: TAILS.bones, flow: TAILS.flow, aux: (p) => [TAILS.at(p), 0] },
  ...PISTOL,
];

// ---------------------------------------------------------------- краска: GLSL, ручки и помощники — в BRUSH на странице

const v3 = (p) => `vec3(${p.map((c) => c.toFixed(3))})`;
const glsl = {
  // видно и краске, и туши
  common: `
const vec3 EYE=${v3(EYE)};
/// Рот: угол вокруг морды, высота черты над ним и расстояние до края губы (меньше нуля — раскрыт).
float around(vec3 p){return atan(p.x,max(p.y-${JAW.toFixed(2)},.05));}
float smile(vec3 p){float a=around(p);return p.z-dot(${v3(SMILE)},vec3(1.,a,a*a));}
float lip(vec3 p){float t=(around(p)-${GRIN[0].toFixed(3)})/${(GRIN[1] - GRIN[0]).toFixed(3)};return abs(smile(p))-(t<0.||t>1.?-.03:.6*pow(max(sin(PI*pow(t,1.2)),0.),.8)-.03);}
`,
  furry: [0, 1], // у этих материалов контур рвётся клочками
  // толщина контура: у глаз и у губы его нет
  pen: `float pen(vec3 r,int m,float w){if(m==2)w*=.85;if(m==5)w*=ss(.15,.9,abs(r.x)+.35*abs(r.z-3.9));
 if(m==0){w*=ss(1.9,2.6,length(vec3(abs(r.x),r.yz)-EYE));if(r.y>2.4&&r.z<13.&&r.x>-.1&&around(r)<1.15)w*=ss(.35,.9,lip(r));}
 return w;}`,
  paint: `
void head(){coat(12.,5.);
 // маска, светлые брови, морда — по углу от носа и высоте
 vec3 p=q;float x=abs(p.x),a=atan(x,p.y+1.),z=p.z+(h-.5)*.75*ss(.25,.8,a),e=(h-.5)*.12;
 c=mix(C(0xa3968f),C(0x857a76),ss(16.6,19.5,p.z));
 c=mix(c,C(0x8d827d),ss(1.35,1.9,a)*.7);
 float top=14.15;top=mix(top,15.05,ss(.06,.34,a));top=mix(top,15.72,ss(.34,.66,a));top=mix(top,14.55,ss(.72,1.2,a));top=mix(top,13.1,ss(1.2,1.62,a));
 top+=.75*ss(1.15,.55,length(vec3(x,p.yz)-vec3(3.7,2.75,15.5))); // конец брови весь чёрный
 float bot=13.55;bot=mix(bot,12.35,ss(.05,.27,a));bot=mix(bot,12.8,ss(.55,1.15,a));bot=mix(bot,13.05,ss(1.2,1.6,a));
 float brow=.98*ss(.1,.24,a)*(1.-ss(1.75,2.2,a));
 c=mix(c,C(0xf3e4c8),cut(z-top+e)*(1.-cut(z-top-brow+e))*ss(0.,.12,brow));
 // лоб: тёмный клин от переносицы
 c=mix(c,C(0x4d433f),cut((.62-.16*(p.z-14.))+(h-.5)*.5-x)*ss(13.7,14.,p.z)*(1.-ss(16.4,17.6,p.z+(h-.5)*2.))*step(0.,p.y));
 // морда и щёки
 float low=1.-cut(z-bot),mz=cut(.86-a+(h-.5)*.22-.05*(12.-p.z));
 c=mix(c,C(0xf3e4c8),low*mz);
 c=mix(c,C(0xe9d9bf),low*(1.-mz)*cut(sin((p.z+a*1.2)*2.4+1.)*.5+(h-.5)*1.4-.28)*ss(1.,1.25,a)*(1.-ss(1.75,2.1,a)));
 c=mix(c,C(0x26211f),cut(top-z)*cut(z-bot)*(1.-cut(a-1.62-(h-.5)*.3))*step(-2.,p.y));
 if(p.z<9.9)c=mix(C(0x857a76),c,ss(9.2,9.9,p.z));
 // уши
 float in_=cut(aux.x+.13+(h-.5)*.12);c=mix(c,C(0x241d1d),in_);
 c=mix(c,C(0xe3d5bf),ss(-.7,-.2,aux.x)*(1.-in_)*step(-.98,aux.x)*.8);
 // губы: черта через всю морду, на концах ямочки
 if(p.y>2.4&&p.z<13.){float w=around(p);ink=max(ink,line(smile(p),.075*(1.2-.1*x))*step(-1.15,w)*step(w,${GRIN[1].toFixed(2)}+.12));
  if(w>0.&&w<${GRIN[1].toFixed(2)}+.05)ink=max(ink,1.-ss(.08,.13,lip(p)));}
 // точки под усами
 float near=length(vec3(x,p.yz)-EYE);
 vec3 roots[3]=vec3[3](${ROOTS.map(v3)});for(int i=0;i<3;i++)c=mix(c,INK,1.-ss(.09,.13,length(vec3(x,p.yz)-roots[i])));
 c=mix(C(0x26211f),c,max(ss(1.95,2.15,near),ss(14.,14.3,p.z)));
 strands();rimK=ss(2.1,2.9,near)*mix(1.,.3,ss(2.5,4.5,p.y));rimT=.12;fold=vec2(.2,.46);foldH=0.;}
/// Спортивный костюм: лампасы по дуге рукава и штанины, резинки, молния, карманы.
void suit(){
 c=C(0x1f4d54)*(.86+.28*n1)*(.93+.14*n2);
 float s=aux.x,t=aux.y,arm=mat==5?1.:step(.02,t),pipe=line(abs(s)-.31,.155)*arm,rib=0.;vec3 cream=C(0xf1dfbd);
 if(mat==4){
  bool cuff=t>2.8&&abs(q.x)>5.2,hem=q.z<5.38&&abs(q.x)<3.9;float zc=q.z+.13*q.y,r=length(q.xy);
  pipe*=1.-ss(2.78,2.8,t);
  if(cuff){c=cream*(.84+.16*n1);rib=line(fract(s*3.4)-.5,.1)*.75;pipe=0.;}
  if(hem){c=C(0x173b42);rib=line(fract(atan(q.x,q.y)*7.6)-.5,.12)*.8;pipe=0.;}
  ink=max(ink,line(t-2.8,.018)*step(5.,abs(q.x)));ink=max(ink,line(q.z-5.39,.05)*step(abs(q.x),3.9)*step(r,4.));
  // стойка воротника: светлый кант
  if(uSelf>.5&&zc>10.36&&abs(q.x)<3.4&&t<.9){pipe=0.;c=mix(c,cream,cut(zc-10.42));ink=max(ink,line(zc-10.42,.035));}
  // молния и карманы
  if(q.y>1.&&abs(q.x)<3.){
   float zip=line(q.x,.135);c=mix(c,mix(cream,C(0x8a7a5c),step(.5,fract(q.z*4.5+step(0.,q.x)*.5))),zip);
   ink=max(ink,line(abs(q.x)-.17,.04));
   vec2 d=vec2(abs(q.x)-1.95,q.z-6.35);float l=dot(d,normalize(vec2(-.5,1.))),w=dot(d,normalize(vec2(1.,.5)));
   float in2=step(abs(l),.72);c=mix(c,cream,line(w,.075)*in2);ink=max(ink,line(w+.13,.05)*in2);
  }
 }else{
  if(q.z<1.42){rib=line(fract(atan(q.y,abs(q.x)-1.95)*3.8)-.5,.12)*.7;c*=.82;pipe=0.;}
  ink=max(ink,line(q.z-1.43,.045));
 }
 c=mix(c,cream*(.86+.18*n1),pipe);ink=max(ink,line(abs(abs(s)-.31)-.19,.026)*arm*step(pipe,.99)*step(abs(s),.62)*(mat==4?step(t,2.8)*step(.05,t):step(1.43,q.z))*.8);
 ink=max(ink,rib*.7);ridge=1.2;rimK=.45;}
bool paint(){
 if(mat==0)head();
 else if(mat==1){coat(9.,4.); // хвост: кольца
  float t=aux.x+(h-.5)*.34,b=t*.985+.12,band=cut(abs(fract(b)-.5)-.235);if(t>6.05)band=1.;
  c=mix(C(0xab9d94),C(0x272120),band);strands();rimK=.55;fold=vec2(.3,.62);foldK=.7;foldH=0.;}
 else if(mat==2){coat(12.,5.);soft=.3; // лапа: пальцы темнее, ладонь — подушечки
  c=mix(C(0xa5978e),C(0x6a5c56),ss(1.6,3.3,aux.x+(h-.5)*.4));
  c=mix(c*mix(.74,1.12,ss(.2,.8,h)),C(0x57474a),cut(aux.y-.52+.12*n1)*ss(.25,.45,aux.x));fold=vec2(.1,.26);foldH=0.;}
 else if(mat==3){coat(12.,5.);soft=.3;
  c=mix(C(0xc9bba8),C(0xd8cab4),ss(.6,2.6,q.y))*mix(.76,1.1,ss(.2,.8,h));c=mix(c,C(0x57474a),ss(.12,.04,q.z));}
 else if(mat==4||mat==5)suit();
 else if(mat==6){ // косынка в крапинку
  c=C(0xd3402a)*(.86+.26*n1)*(.94+.12*n2);c*=1.-.16*step(.55,sin(dot(q,vec3(9.,3.,12.)))*sin(dot(q,vec3(-10.,2.,9.))));ridge=1.2;}
 else if(mat==20)eye(EYE,.36+.5*(abs(q.x)-EYE.x),-1.05-.1*(abs(q.x)-EYE.x),.54,.26,C(0xffc233),C(0xd9701a),C(0x2b2422));
 else if(mat==21){plain();ink=max(line(abs(fract(around(q)*5.2+.1)-.5)-.5,.05),ss(-.08,-.03,lip(q)));}
 else return false;
 return true;}`,
};

export default {
  key: 'enot', name: 'Шнырь', alt: 'Енот Шнырь', rig, parts: PARTS, glsl,
  /// Повадки — функции для страницы (пишутся туда текстом, поэтому снаружи себя видят только её помощников).
  /// `size: {leg, arm}` — размах движений (обычно считается сам); `mid`, `face` — высота середины и лица для камеры; `eye` — глаз от кости
  /// головы; `moves` — свои idle(t,a), walk(ph,a), run(ph,a), crouch(t,ph,move,a), dash(t,a), jump(t,a), push(t,a); `pace` — шаг;
  /// `tune(p,a,dt)` — поправить готовую позу; `drive(put,{Q,P,B,REST,p,d,actor})` — повернуть свои кости; `hang(i,d,a)` — висячее;
  /// `grip: {R,L}` — хват; `own(q,p,gun,a)` — поправить вид от первого лица; `shot` — ракурс лица в списке.
  page: { size: { leg: 1, arm: 1 } },
};
