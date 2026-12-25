// Очкарик — крот из погреба: бархатная туша без шеи, круглые очки с трещиной, нос-хобот, лапы-лопаты, жилет на пуговицах и земля на плечах.
import { min, max, abs, hypot, sin, cos, exp, atan2, PI, clamp, mix, step, add, sub, dot, cross, norm, melt, carve, armpit, egg, cone, tuft, tufts, box, flip, side, only, chain, along, curve, hairs, skeleton, paws, PISTOL, MAT } from './kit.mjs';
import { slimFeet, bodyBones, SKIN, each, tipOf, comb, nakedTail, tuftBones } from './krysa.mjs';

// ---------------------------------------------------------------- суставы

const NECK = [0, 0.5, 8.9];
const SHOULDER = [3.35, 0, 8.3], ELBOW = [6.1, -0.55, 6.9], WRIST = [7.75, 0.5, 5.2];
const HIP = [1.75, 0, 4.4], KNEE = [2.6, 0.6, 2.75], ANKLE = [2.75, -0.3, 0.95], BALL = [2.75, 1.7, 0.4];
const TAIL = [[0, -3.0, 3.7], [0, -4.4, 3.4], [0, -5.7, 3.9], [0, -6.5, 5.0]];
/// Лопата: ладонь широкая, пальцы короткие, дальше одни когти.
const SPADE = [
  ['idx', [[1.5, 0, 0.98], [2.15, 0.1, 1.12], [2.6, 0.3, 1.18]], [0.56, 0.53, 0.47]],
  ['mid', [[1.65, 0, 0.1], [2.4, 0.1, 0.1], [2.9, 0.32, 0.1]], [0.58, 0.55, 0.49]],
  ['pin', [[1.45, 0, -0.8], [2.05, 0.1, -0.95], [2.5, 0.3, -1.02]], [0.54, 0.51, 0.45]],
  ['thu', [[0.6, 0.3, 1.1], [1.15, 0.6, 1.65], [1.6, 0.75, 1.9]], [0.56, 0.51, 0.45]],
];
const HAND = paws({ elbow: ELBOW, wrist: WRIST, size: 1.28, wide: 1.25, fingers: SPADE }), FEET = slimFeet({ ankle: ANKLE, ball: BALL, wide: 1.4, long: 0.95, thick: 0.85 }), NAKED = nakedTail(TAIL, 0.6, 0.24);
const { F } = HAND;
const rig = skeleton({
  at: { hips: [0, 0, 4.7], spine: [0, 0, 5.8], chest: [0, 0, 7.2], neck: [0, 0, 8.3], head: NECK, ear: [3.0, -0.3, 12.0], shoulder: SHOULDER, elbow: ELBOW, wrist: WRIST, hip: HIP, knee: KNEE, ankle: ANKLE, ball: BALL },
  hand: HAND, tail: TAIL,
});

// ---------------------------------------------------------------- голова

const EYE = [1.55, 3.25, 12.6], EYE_R = 1.28;
/// Очки: середина стекла, куда смотрит, радиус оправы.
const LENS = [1.75, 4.95, 12.6], lensN = norm([0.26, 1, 0.1]), lensU = norm(cross(lensN, [0, 0, 1])), lensV = cross(lensU, lensN), RIM = 1.56;
const onLens = (p) => { const r = sub(p, LENS); return [dot(r, lensU), dot(r, lensV), dot(r, lensN)]; };
const NAPE = each([
  [[0.9, -2.2, 13.2], [1.1, -3.1, 13.2], [1.3, -3.9, 12.8], 0.42], [[2.0, -1.8, 12.6], [2.6, -2.6, 12.4], [3.0, -3.3, 11.9], 0.42],
  [[1.1, -2.6, 11.6], [1.3, -3.5, 11.2], [1.5, -4.2, 10.5], 0.48], [[2.5, -1.7, 11.2], [3.2, -2.4, 10.8], [3.7, -3.0, 10.1], 0.46], [[3.1, -0.4, 11.0], [3.7, -0.9, 10.6], [4.2, -1.5, 9.9], 0.42],
  [[2.4, -2.0, 9.8], [3.0, -2.9, 9.2], [3.4, -3.6, 8.3], 0.52], [[3.2, 0.7, 10.0], [3.8, 0.4, 9.5], [4.2, -0.1, 8.7], 0.42], [[2.9, 1.8, 9.4], [3.3, 1.7, 8.8], [3.6, 1.3, 8.1], 0.4],
]);
const CREST = [
  tuft([0.1, -2.6, 12.4], [0.1, -3.6, 12.2], [0.1, -4.4, 11.6], 0.48, 0.07), tuft([0.2, -2.8, 10.6], [0.2, -3.8, 9.9], [0.2, -4.5, 9.0], 0.55, 0.07),
  tuft([0.1, -0.9, 14.0], [0.1, -1.8, 14.4], [0, -2.9, 14.3], 0.42, 0.07), tuft([-1.2, -0.7, 13.8], [-1.6, -1.5, 14.1], [-1.9, -2.4, 13.9], 0.38, 0.07), tuft([1.5, -0.9, 13.7], [1.8, -1.7, 13.9], [2.1, -2.6, 13.6], 0.38, 0.07),
];
const HAIR = NAPE.concat(CREST);
const SMILE = [9.7, 0.1, 1.05], GRIN = [0.0, 1.1], JAW = 1.4; // как у Шныря: лист, острый с обоих концов
const round = (x, y) => atan2(x, max(y - JAW, 0.05));
const lip = (x, y, z) => {
  const a = round(x, y), t = (a - GRIN[0]) / (GRIN[1] - GRIN[0]);
  return abs(z - SMILE[0] - SMILE[1] * a - SMILE[2] * a * a) - (t < 0 || t > 1 ? -1 : 0.62 * sin(PI * t ** 1.15) ** 0.8 - 0.03);
};
const slitOf = (ex, ez) => max(ez - 0.3 - 0.36 * ex, -ez - 0.78 + 0.05 * ex, ex - 1.16 + 0.3 * (ez - 0.2) ** 2, -ex - 1.06 + 0.35 * (ez + 0.2) ** 2);
const snout = (x, y, z) => melt(cone(x, y, z, [0, 3.0, 11.0], [0, 6.2, 11.75], 1.9, 1.12), cone(x, y, z, [0, 6.2, 11.75], [0, 8.1, 12.45], 1.1, 0.74), 0.3);
const skull = (x, y, z) => {
  const a = abs(x);
  let d = egg(x, y, z, 0, 0.7, 11.1, 3.65, 3.55, 3.5);
  d = melt(d, egg(a, y, z, 1.75, 2.0, 9.9, 1.95, 2.2, 1.75), 1.2);
  d = melt(d, snout(x, y, z), 1.0);
  d = melt(d, hypot(a - EYE[0], y - EYE[1], z - EYE[2]) - EYE_R - 0.2, 0.4);
  d = melt(d, cone(a, y, z, [0.4, 4.5, 12.95], [2.6, 3.2, 13.7], 0.48, 0.15), 0.45);
  d = tufts(x, y, z, HAIR, d, 0.35);
  const ex = a - EYE[0], ez = z - EYE[2], ball = hypot(ex, y - EYE[1], ez), s = slitOf(ex, ez) - 0.06;
  d = carve(d, max(s, ball - EYE_R - 0.34, EYE[1] - y), 0.1);
  return max(d, min(EYE_R + 0.01 - ball, 0.1 - s, y - EYE[1] + 0.05));
};
const headIn = (x, y, z) => {
  let d = skull(x, y, z);
  if (y > 1.6 && z < 12 && z > 8 && d > -1.2 && d < 1) d = carve(d, max(lip(x, y, z), -0.6 - d, 1.6 - y), 0.08);
  return melt(d, egg(x, y, z, 0, -0.4, 8.6, 3.5, 2.9, 2.3), 0.9);
};
const teeth = (x, y, z) => { const d = skull(x, y, z); return max(d + 0.2, -d - 0.9, lip(x, y, z) - 0.12, 1.5 - y); };
/// Пятачок: два больших сопла вперёд.
const nose = (x, y, z) => {
  const c = [0, 8.3, 12.6], d = melt(egg(x, y, z, ...c, 1.12, 0.72, 0.98), egg(x, y, z, 0, 7.7, 12.3, 0.82, 0.7, 0.78), 0.3);
  return carve(d, egg(abs(x), y, z, 0.45, 9.0, 12.72, 0.25, 0.55, 0.4), 0.1);
};
const eyes = (x, y, z) => hypot(abs(x) - EYE[0], y - EYE[1], z - EYE[2]) - EYE_R;
/// Оправа, переносица и дужки: лежат на хоботе и за висками.
const ARMS = [add(add(LENS, lensU, RIM), lensN, -0.1), [3.75, 3.6, 12.85], [4.0, 1.2, 12.95], [3.75, -0.6, 12.6], [3.5, -1.3, 11.8]];
const bridge = [add(LENS, lensU, -RIM * 0.92), [0, 5.45, 13.35]];
const glasses = (x, y, z) => {
  const a = abs(x), [u, v, n] = onLens([a, y, z]), ring = hypot(hypot(u, v) - RIM, n * 0.85) - 0.24;
  let d = min(ring, cone(a, y, z, add(bridge[0], lensV, 0.35), bridge[1], 0.17, 0.17));
  let e = 1e9; for (let i = 0; i < 24; i++) e = min(e, cone(a, y, z, curve(ARMS, i / 6), curve(ARMS, (i + 1) / 6), 0.17, 0.17));
  d = melt(d, e, 0.1);
  return min(d, box(...sub([a, y, z], ARMS[0]), 0.24, 0.3, 0.3, 0.1));
};
/// Стекло — плоский кружок в оправе.
const lenses = () => {
  const pos = [], nor = [], index = [], K = 32;
  for (const m of [1, -1]) {
    const f = (p) => [p[0] * m, p[1], p[2]], b = pos.length;
    pos.push(f(LENS)); nor.push(f(lensN));
    for (let k = 0; k < K; k++) { const a = k / K * PI * 2; pos.push(f(add(add(LENS, lensU, RIM * cos(a)), lensV, RIM * sin(a)))); nor.push(f(lensN)); index.push(b, ...(m < 0 ? [b + 1 + k, b + 1 + (k + 1) % K] : [b + 1 + (k + 1) % K, b + 1 + k])); }
  }
  return { pos, nor, index };
};
const pad = (x, z) => { let y = 10; while (skull(x, y, z) > 0) y -= 0.02; return [x, y, z]; };
const ROOTS = [pad(1.0, 11.75), pad(1.12, 11.35), pad(0.95, 10.95)];
const WHISKERS = [[ROOTS[0], [2.9, 6.9, 12.3], [4.7, 6.3, 12.5]], [ROOTS[1], [3.0, 6.5, 11.75], [4.9, 5.8, 11.6]], [ROOTS[2], [2.8, 6.3, 11.2], [4.6, 5.7, 10.8]]].flatMap((w) => [w, w.map(flip)]);

// ---------------------------------------------------------------- туша

const trunk = (x, y, z) => melt(egg(x, y, z, 0, 0, 6.2, 4.0, 3.55, 3.0), egg(x, y, z, 0, -0.3, 8.3, 3.55, 2.95, 2.0), 1.2);
const arm = (x, y, z) => melt(cone(x, y, z, SHOULDER, ELBOW, 1.8, 1.55), cone(x, y, z, ELBOW, add(WRIST, F, 0.1), 1.55, 1.05), 0.2);
const leg = (x, y, z) => melt(cone(x, y, z, HIP, KNEE, 1.95, 1.55), cone(x, y, z, KNEE, add(ANKLE, [0, 0, 1], 0.2), 1.5, 1.0), 0.3);
const SHAG = each([
  [[4.9, -1.2, 8.2], [5.6, -2.1, 7.7], [6.0, -2.7, 6.8], 0.55], [[6.3, -1.4, 7.0], [7.0, -2.1, 6.4], [7.4, -2.5, 5.5], 0.55], [[5.7, -1.2, 5.9], [6.2, -1.8, 5.1], [6.6, -2.1, 4.2], 0.5], [[7.3, -0.5, 6.0], [7.9, -1.0, 5.3], [8.3, -1.3, 4.4], 0.46],
  [[4.6, 0.6, 9.2], [5.6, 0.4, 8.8], [6.4, 0.0, 7.9], 0.5], [[4.0, -0.9, 9.4], [5.0, -1.6, 9.3], [5.8, -2.3, 8.6], 0.52],
  [[3.3, 0.4, 3.6], [4.1, 0.1, 3.2], [4.7, -0.3, 2.4], 0.5], [[2.8, -0.9, 3.4], [3.3, -1.7, 2.8], [3.6, -2.2, 1.9], 0.5], [[3.6, 0.6, 2.4], [4.1, 0.3, 1.9], [4.4, 0.0, 1.3], 0.4], [[1.6, -2.4, 4.0], [1.9, -3.3, 3.4], [2.1, -3.9, 2.5], 0.55], [[2.9, -1.9, 4.6], [3.6, -2.6, 4.1], [4.0, -3.1, 3.2], 0.52],
]);
const PIT = armpit({ trunk: (x, y, z) => min(trunk(x, y, z), leg(x, y, z)), arm, shoulder: SHOULDER, elbow: ELBOW, wide: 0.45, from: [-0.9, 0.7] });
const body = (x, y, z) => {
  const a = abs(x);
  let d = melt(trunk(x, y, z), arm(a, y, z), 0.7);
  d = melt(d, melt(leg(x, y, z), leg(-x, y, z), 0.4), 0.7);
  return tufts(x, y, z, SHAG, PIT.slit(d, x, y, z), 0.35);
};
const spine = (p) => chain(p, ['hips', 'spine', 'chest'], [[0, 0, 5.2], [0, 0, 6.6]], [[0, 0, 1], [0, 0, 1]], [0.9, 0.9]);
const skinW = bodyBones({ trunk, arm, pit: PIT, shoulder: SHOULDER, elbow: ELBOW, wrist: WRIST, hip: HIP, knee: KNEE, ankle: ANKLE, low: [5.0, 3.4], neck: [9.6, 10.8] });
const bodyW = tuftBones({ list: SHAG, skin: skinW, base: (p) => { const q = [abs(p[0]), p[1], p[2]]; return min(trunk(...p), arm(...q), leg(...q)); } });

// ---------------------------------------------------------------- жилет: клин на груди, два мыска внизу, пуговицы

const vneck = (x, y, z) => (y > 0 ? (abs(x) - (z - 6.0) * 0.78) * 0.78 : 9.9 - z);
const armhole = (x, y, z) => (abs(x) < 1.8 ? 9 : hypot((y + 0.1) / 2.15, (z - 8.5) / 2.35) - 1);
const hemline = (x, y, z) => z - (3.95 - 0.95 * max(1 - abs(abs(x) - 1.15) / 1.15, 0) * step(0.5, 2.2, y));
const trim = (x, y, z) => min(vneck(x, y, z), armhole(x, y, z) * 1.8, hemline(x, y, z) * 0.85);
const vest = (x, y, z) => {
  const t = trunk(x, y, z), turn = atan2(x, y);
  const crease = 0.07 * exp(-(((z - 4.9) / 0.6) ** 2)) * sin(turn * 9 + 1.7 * sin(turn * 2)) + 0.05 * exp(-(((z - 6.6) / 0.9) ** 2)) * sin(z * 4 - abs(x) * 3);
  // правая пола поверх левой
  const over = y > 0 ? 0.09 * step(-0.42, -0.36, x) * step(3.4, 2.4, x) : 0;
  return max(abs(t - 0.2 - crease - over) - 0.13, -trim(x, y, z), z - 10.6);
};
const front = (x, z, f = vest) => { let y = 6; while (f(x, y, z) > 0 && y > 0) y -= 0.02; return [x, y, z]; };
const BUTTONS = [5.75, 4.9, 4.05].map((z) => front(0.05, z));
const buttons = (x, y, z) => { let d = 1e9; for (const b of BUTTONS) { const q = sub([x, y, z], b), r = hypot(q[0], q[2]); d = min(d, max(hypot(max(r - 0.2, 0), q[1] - 0.05) - 0.12, 0.075 - hypot(abs(q[0]) - 0.1, q[2]))); } return d; };
/// Цепочка от пуговицы в карман.
const CHAIN = (() => { const a = BUTTONS[1], b = front(-2.0, 5.75); return Array.from({ length: 13 }, (_, i) => { const t = i / 12, p = front(mix(a[0], b[0], t), mix(a[2], b[2], t) - 0.75 * sin(PI * t)); return add(p, [0, 0.1, 0]); }); })();
const links = (x, y, z) => { let d = 1e9; CHAIN.forEach((c, i) => { d = min(d, i % 2 ? egg(x, y, z, ...c, 0.17, 0.09, 0.12) : egg(x, y, z, ...c, 0.12, 0.1, 0.16)); }); return d; };

// ---------------------------------------------------------------- земля: комья на плечах, коленях и макушке

const lump = (x, y, z) => 0.12 * sin(x * 5.1 + 1) * sin(y * 4.7) * sin(z * 5.3 + 2) + 0.05 * sin(x * 11 + z * 7) * sin(y * 12);
const clods = (list) => (x, y, z) => { let d = 1e9; for (const [c, r] of list) d = melt(d, egg(x, y, z, ...c, r, r, r * 0.72), 0.12); return d + lump(x, y, z); };
const CLODS = [[[4.4, 0.3, 9.85], 0.66], [[5.1, -0.3, 9.4], 0.44], [[4.2, -0.8, 9.9], 0.42], [[-4.7, 0.5, 9.7], 0.6], [[-4.2, 1.1, 9.55], 0.36], [[-5.2, -0.1, 9.2], 0.38], [[2.75, 2.15, 3.15], 0.42], [[3.2, 1.95, 2.7], 0.3], [[-2.6, 2.2, 2.95], 0.45], [[-3.2, 1.8, 3.3], 0.28]];
const HATS = [[[0.9, 0.2, 14.62], 0.66], [[1.6, -0.3, 14.3], 0.42], [[0.35, 1.0, 14.6], 0.34], [[-1.4, 0.6, 14.35], 0.3]];
const TURF = [tuft([1.0, 0.1, 14.9], [1.1, 0.3, 15.9], [1.6, 0.6, 16.6], 0.13, 0.05), tuft([0.8, 0, 14.9], [0.7, 0, 15.8], [0.3, -0.2, 16.4], 0.12, 0.05), tuft([1.2, -0.1, 14.8], [1.5, -0.2, 15.5], [2.1, -0.5, 15.9], 0.12, 0.05)];

// ---------------------------------------------------------------- части

const M = { FUR: 0, BODY: 1, HAND: 2, FOOT: 3, TAIL: 4, NOSE: 5, VEST: 6, RIM: 7, LENS: 8, EARTH: 9, BUTTON: 10, CLAW: 11, GRASS: 12 };
const headW = (p) => { const n = step(9.9, 8.4, p[2] + 0.18 * p[1]); return [['neck', n * 0.7], ['chest', n * 0.3], ['head', 1 - n]]; };
const headFlow = (p) => comb(p, HAIR, norm(sub(p, [0, 10.5, 12.2])), 0.35);
const bodyFlow = (p) => {
  const q = [abs(p[0]), p[1], p[2]], s = Math.sign(p[0]) || 1;
  let v = [0, -0.2, -1];
  if (arm(...q) < trunk(...q)) { const d = along(q, [SHOULDER, ELBOW, WRIST])[3]; v = [d[0] * s, d[1], d[2]]; }
  return comb(p, SHAG, v, 0.3);
};
const CLAWS = HAND.claws(4.3, 0.43), TOES = FEET.claws(1.1, 0.2);
const parts = [
  { name: 'голова', mat: M.FUR, head: true, sdf: headIn, lo: [-5.2, -5.4, 6.1], hi: [5.2, 9.6, 16.3], cell: 0.16, bones: headW, flow: headFlow, aux: (p) => [tipOf(p, HAIR), 0] },
  { name: 'нос', mat: M.NOSE, head: true, sdf: nose, lo: [-1.4, 6.7, 11.2], hi: [1.4, 9.5, 13.9], cell: 0.09, bones: only('head') },
  { name: 'глаза', mat: MAT.EYE, head: true, sdf: eyes, lo: [-3.1, 1.8, 11.1], hi: [3.1, 4.8, 14.1], cell: 0.2, bones: only('head') },
  { name: 'зубы', mat: MAT.TEETH, head: true, sdf: teeth, lo: [0, 1.4, 8], hi: [4, 6, 11.6], cell: 0.1, bones: only('head') },
  { name: 'оправа', mat: M.RIM, head: true, sdf: glasses, lo: [-4.6, -2, 10.6], hi: [4.6, 6, 14.7], cell: 0.1, bones: only('head') },
  { name: 'стёкла', mat: M.LENS, head: true, thin: true, ink: false, tiny: true, mesh: lenses, bones: only('head'), aux: (p) => onLens([abs(p[0]), p[1], p[2]]).slice(0, 2) },
  { name: 'усы', mat: MAT.WHISKER, head: true, thin: true, tiny: true, mesh: () => hairs(WHISKERS, 0.06), bones: only('head') },
  { name: 'земля на макушке', mat: M.EARTH, head: true, sdf: clods(HATS), lo: [-2.2, -1.2, 13.6], hi: [2.5, 1.8, 15.6], cell: 0.1, bones: only('head') },
  { name: 'травинки', mat: M.GRASS, head: true, thin: true, tiny: true, sdf: (x, y, z) => tufts(x, y, z, TURF, 1e9, 0.01), lo: [-0.2, -1, 14.5], hi: [2.5, 1.1, 17], cell: 0.07, bones: only('head') },
  { name: 'тело', mat: M.BODY, sdf: body, lo: [-9.2, -4.8, 0.7], hi: [9.2, 4.2, 10.9], cell: 0.185, bones: bodyW, flow: bodyFlow, aux: (p) => [tipOf(p, SHAG), 0] },
  { name: 'жилет', mat: M.VEST, sdf: vest, lo: [-4.7, -4.2, 2.6], hi: [4.7, 4.4, 10.8], cell: 0.14, bones: spine, aux: (p) => [trim(...p), 0] },
  { name: 'пуговицы', mat: M.BUTTON, sdf: buttons, lo: [-0.5, 2.6, 3.5], hi: [0.6, 4.6, 6.3], cell: 0.06, bones: spine },
  { name: 'цепочка', mat: MAT.GOLD, tiny: true, sdf: links, lo: [-2.4, 2, 3.8], hi: [0.4, 4.8, 6.3], cell: 0.055, bones: spine },
  { name: 'комья', mat: M.EARTH, sdf: clods(CLODS), lo: [-6, -1.8, 2.1], hi: [6, 3, 11], cell: 0.11, bones: (p) => skinW(CLODS.reduce((a, b) => (hypot(...sub(p, b[0])) < hypot(...sub(p, a[0])) ? b : a))[0]) },
  { name: 'кисть', mat: M.HAND, sdf: HAND.sdf, lo: [5.4, -2.8, -0.2], hi: [13.4, 5, 7.2], cell: 0.14, bones: HAND.bones, twin: true, flow: () => F, aux: HAND.local },
  { name: 'ступня', mat: M.FOOT, sdf: FEET.sdf, lo: [0.4, -2.2, -0.3], hi: [5.2, 4.2, 2.6], cell: 0.13, bones: FEET.bones, twin: true, flow: () => [0, 1, 0] },
  { name: 'когти', mat: M.CLAW, sdf: (x, y, z) => tufts(x, y, z, CLAWS, 1e9, 0.01), lo: [5.6, -2.8, -3], hi: [14.6, 6.4, 6], cell: 0.11, bones: HAND.bones, twin: true, aux: HAND.local },
  { name: 'когти ног', mat: MAT.CLAW, tiny: true, sdf: (x, y, z) => tufts(x, y, z, TOES, 1e9, 0.01), lo: [0.8, 2, 0], hi: [5, 4.9, 1], cell: 0.08, bones: only('toeR'), twin: true },
  { name: 'хвост', mat: M.TAIL, sdf: NAKED.sdf, lo: [-1, -7.4, 2.4], hi: [1, -2, 5.9], cell: 0.13, bones: NAKED.bones, flow: NAKED.flow, aux: (p) => [NAKED.at(p), 0] },
  ...PISTOL,
];

// ---------------------------------------------------------------- краска

const v3 = (p) => `vec3(${p.map((c) => c.toFixed(3))})`, W = (GRIN[1] - GRIN[0]).toFixed(3), G0 = GRIN[0].toFixed(3), G1 = GRIN[1].toFixed(3);
const glsl = {
  common: `
const vec3 EYE=${v3(EYE)};
float around(vec3 p){return atan(p.x,max(p.y-${JAW.toFixed(2)},.05));}
float smile(vec3 p){float a=around(p);return p.z-dot(${v3(SMILE)},vec3(1.,a,a*a));}
float lip(vec3 p){float t=(around(p)-${G0})/${W};return abs(smile(p))-(t<0.||t>1.?-.03:.62*pow(max(sin(PI*pow(t,1.15)),0.),.8)-.03);}
float slit(vec3 p){float x=abs(p.x)-EYE.x,z=p.z-EYE.z;return max(max(z-.3-.36*x,-z-.78+.05*x),max(x-1.16+.3*(z-.2)*(z-.2),-x-1.06+.35*(z+.2)*(z+.2)));}
`,
  furry: [0, 1],
  pen: `float pen(vec3 r,int m,float w){if(m==2||m==3||m==4)w*=.85;if(m==7||m==10||m==12)w*=.6;if(m==9)w*=.7;if(m==11)w*=.8;
 if(m==0){w*=ss(1.3,1.9,length(vec3(abs(r.x),r.yz)-EYE));if(r.y>1.6&&r.z<11.6&&r.x>-.1&&around(r)<1.3)w*=ss(.2,.7,lip(r));}
 return w;}`,
  paint: SKIN + `
/// Бархат: короткий ворс, к свету синеет.
void velvet(float tip,float e){vec3 lo=C(0x3f3d47),hi=C(0x625f6c);c=mix(lo,hi,ss(.3,.75,n1*.6+.4*h));c=mix(c,C(0x4a3d38),cut(noise(q*1.1+7.)-.72)*.5);
 float t=tip+(h-.5)*.3;c*=mix(.72,1.,ss(.02,.35,t+step(tip,.001)));c=mix(c,C(0x8d8995),ss(.45,.9,t)*.7);}
void head(){coat(14.,6.);vec3 p=q;float x=abs(p.x),e=(h-.5)*.6;velvet(aux.x,e);
 // хобот розовый, край шерсти рваный
 float pink=ss(-.12,.12,p.y-5.9-.35*(p.z-11.6)*step(p.z,11.6)*-1.+e*1.1+.5*abs(sin(atan(p.x,p.z-11.8)*3.)));
 if(pink>.5){fur=false;vec3 keep=c;bare(C(0xec968c),C(0xc4675f));ink=max(ink,line(fract(p.y*1.5+.25*n1)-.5,.03)*ss(6.6,7.2,p.y)*step(12.,p.z)*.45);if(p.y>8.){c=C(0x4a1c20);ink=0.;} // в ноздрях темно
 }
 // щёки и подбородок светлее
 c=mix(c,C(0x77727f),(1.-pink)*ss(11.2,9.8,p.z+e)*ss(1.,3.,p.y)*.75);
 vec3 roots[3]=vec3[3](${ROOTS.map(v3)});for(int i=0;i<3;i++)ink=max(ink,1.-ss(.07,.11,length(vec3(x,p.yz)-roots[i])));
 if(p.y>1.6&&p.z<11.8&&p.z>8.){float w=around(p),s=smile(p);ink=max(ink,line(s,.075)*step(-1.1,w)*step(w,${G1}+.13));
  if(w>0.&&w<${G1}+.05)ink=max(ink,1.-ss(.07,.12,lip(p)));}
 float near=length(vec3(x,p.yz)-EYE),s=slit(p),front=ss(EYE.y-.2,EYE.y+.4,p.y);
 c=mix(c,C(0x2a2830),ss(.5,.05,s+e*.3)*front*.6*ss(2.4,1.7,near));
 float ex=x-EYE.x,top=p.z-EYE.z-.3-.36*ex;
 if(p.y>EYE.y)ink=max(ink,max((1.-ss(.07,.12,s))*ss(1.92,1.74,near),ss(2.3,2.1,near)*(1.-cut(top-.36+.12*ex+.12*(h-.5)))*cut(top)*step(-1.4,ex)*step(ex,1.35)));
 if(fur){strands();rimT=.1;fold=vec2(.2,.46);foldH=0.;rimK=ss(1.5,2.2,near)*1.1;}}
bool paint(){
 if(mat==0)head();
 else if(mat==1){coat(14.,6.);velvet(aux.x,0.);strands();rimT=.1;rimK=1.1;fold=vec2(.2,.46);foldH=0.;}
 else if(mat==2){palmy(C(0xec958b),C(0xbd625b),C(0xf7bcae),1.28);
  // руки по локоть в земле: у когтей и в складках
  c=mix(c,C(0x5b4032),cut(noise(q*1.7)*.6+n2*.4-.8+.4*ss(2.4,3.9,aux.x))*.6);}
 else if(mat==3){bare(C(0xea938a),C(0xbf6760));ink=max(ink,line(fract(q.y*1.1+.2*n1)-.5,.03)*ss(1.4,1.8,q.y)*ss(3.,2.4,q.y)*step(.5,q.z)*.5);c=mix(c,C(0x6a4736),ss(.75,.05,q.z+(n1-.5)*.7)*.8);}
 else if(mat==4)ringy(C(0xe28c84),C(0xb65f5a));
 else if(mat==5){bare(C(0xf0918a),C(0xcf6460));gloss=.9;c=mix(c,C(0x5a2426),ss(.46,.3,length((vec2(abs(q.x)-.45,q.z-12.72))/vec2(1.,1.5)))*step(7.6,q.y));gloss*=ss(.3,.5,length((vec2(abs(q.x)-.45,q.z-12.72))/vec2(1.,1.5)));}
 else if(mat==6){ // жилет: мелкая ёлочка, кант строчкой, карман
  c=C(0x9a6239)*(.85+.28*n1)*(.94+.12*n2);float zig=abs(fract(q.x*1.3)-.5)*2.;c*=1.-.13*step(.55,fract((q.z+zig*.35)*3.2));
  float e=aux.x;c=mix(c,C(0x7a4826),ss(.2,.17,e));ink=max(ink,line(e-.19,.02)*.8);ink=max(ink,line(e-.36,.026)*step(.45,fract((q.x+q.y+q.z)*2.6))*.7);
  if(q.y>1.){ink=max(ink,line(q.x+.4,.035)*step(q.z,6.));
   vec2 d=vec2(abs(q.x)-2.05,q.z-5.75-.12*(abs(q.x)-2.05));float in_=step(abs(d.x),.72);
   c=mix(c,C(0x7a4826),line(d.y,.15)*in_);ink=max(ink,(line(abs(d.y)-.15,.026)*in_+line(abs(d.x)-.72,.026)*step(abs(d.y),.15)));
   ink=max(ink,line(d.y+.28,.024)*in_*step(.45,fract(q.x*3.))*.7);}
  else ink=max(ink,line(q.x,.03)*.7);
  c=mix(c,C(0x5b4032),cut(noise(q*1.3+3.)-.72)*.6);ridge=1.3;rimK=.6;}
 else if(mat==7){c=mix(C(0xf3e6c8),C(0xd4bd8f),ss(.5,.85,n1));gloss=.55;soft=.12;foldK=.6;}
 else if(mat==8){ // стекло: рисуем только блик и трещину, остальное — дыра
  vec2 at=aux;float d=-at.x*.6+at.y*.8,a=0.;if((d>.88&&d<1.1)||(d>1.2&&d<1.28))a=1.;
  c=C(0xfffaf0);ink=0.;
  if(q.x<0.){vec2 k=at-vec2(.5,-.55);float an=atan(k.y,k.x),l=length(k);
   // лучи от удара: ломаные, к концу тоньше
   for(int i=0;i<6;i++){float fi=float(i),t=.5+fi*1.05,far=i==1?1.75:i==2?1.5:i==3?.8:.62,jag=.13*(abs(fract(l*2.1+fi*.37)-.5)*4.-1.)*ss(0.,.3,l),w=abs(sin(an-t-jag))*l,thin=1.-.7*l/far;
    if(cos(an-t)>0.&&l<far){if(w<.075*thin)a=1.;if(w<.036*thin)ink=1.;}}}
  if(a<.5)discard;done=true;}
 else if(mat==9){c=mix(C(0x7a563c),C(0x4a3022),ss(.3,.7,n1*.5+.5*noise(q*5.)));c=mix(c,C(0xa98a63),cut(noise(q*7.)-.78));ridge=1.5;soft=.1;}
 else if(mat==10){c=C(0x3a2a22)*(.9+.3*n1);gloss=.6;}
 else if(mat==11){c=mix(C(0xf0dfb8),C(0xfff4da),ss(3.6,5.4,aux.x));c=mix(c,C(0xb98c5a),ss(4.4,3.5,aux.x+(n1-.5)*.6)*.7);gloss=.45;soft=.1;}
 else if(mat==12){c=C(0x7f9a3a)*(.85+.3*n1);}
 else if(mat==20){ink=ss(-.09,-.05,slit(q));eye(EYE,.2+.32*(abs(q.x)-EYE.x),-.78,.3,.24,C(0x4a3326),C(0x231814),C(0x55525d));}
 else if(mat==21){plain();ink=max(line(abs(fract(around(q)*4.6+.2)-.5)-.5,.045),ss(-.08,-.03,lip(q)));}
 else return false;
 return true;}`,
};


export default {
  key: 'krot', name: 'Очкарик', alt: 'Крот Очкарик', rig, parts, glsl,
  page: {
    face: 11.6, mid: 7.8, pace: { walk: { cycle: 1.1, reach: 3.6, stance: 0.62 }, run: { cycle: 0.6, reach: 4.4, stance: 0.38 } },
    moves: {
      // принюхивается: хобот ходит короткими рывками
      idle(t) { const p = idle(t), sniff = step(0.1, 0.5, sin(t * 0.9)) * sin(t * 13) * 0.035; return { ...p, gp: p.gp + 0.05 + sniff, hx: p.hx * 0.6, ARx: 2.6, ALx: 2.6, ARy: 2.4, ALy: 2.9, ARz: -2.7 + 0.12 * sin(t * 2.3), ALz: -2.3 + 0.12 * sin(t * 2.3) }; },
      // вперевалку: туша переваливается с ноги на ногу, голова держит горизонт
      walk(ph) { const p = walk(ph), s = sin(ph * TAU + 0.15); return { ...p, hx: s * 0.75, hr: s * 0.17, sr: -s * 0.05, hw: p.hw * 1.3, gr: s * 0.07, ARx: p.ARx + 1.0, ALx: p.ALx + 1.0, ARy: p.ARy * 0.7 + 0.9, ALy: p.ALy * 0.7 + 0.9, ARz: p.ARz + 0.9, ALz: p.ALz + 0.9 }; },
      run(ph) { const p = run(ph), s = sin(ph * TAU - 0.25); return { ...p, hr: s * 0.13, hx: s * 0.45, hp: -0.22, ARx: p.ARx + 0.9, ALx: p.ALx + 0.9, ARy: p.ARy * 0.8 + 0.6, ALy: p.ALy * 0.8 + 0.6 }; },
      // ныряет головой вперёд, лопаты перед носом
      dash(t) {
        const p = dash(t), k = step(0.12, 0.2, t) * step(0.6, 0.47, t), g = { hp: -0.98, gp: -0.3, hz: -1.1 };
        for (const s of 'RL') Object.assign(g, { ['A' + s + 'x']: -1.1, ['A' + s + 'y']: 1.7, ['A' + s + 'z']: 5.8, ['p' + s + 'x']: 1, ['p' + s + 'y']: 0.4, ['p' + s + 'z']: 0.2, ['u' + s]: 1, ['f' + s + 'x']: 0.05, ['f' + s + 'y']: 0.1, ['f' + s + 'z']: 1, ['n' + s + 'x']: 0.45, ['n' + s + 'y']: 0.9, ['n' + s + 'z']: 0, ['c' + s]: 0.05 });
        return blend(p, { ...p, ...g }, k);
      },
    },
    /// Когти длинные: в кулак не сжать, ладонь всегда приоткрыта.
    tune(p) { return { ...p, cR: p.cR * 0.42, cL: p.cL * 0.42, gz: p.gz - 0.8 }; },
    /// Держит, как все, но кулак не до конца: длинные когти обхватывают ствол, а не протыкают ладонь.
    drive(put, { Q, B, actor }) {
      const g = actor.gun; if (!g) return;
      const { F, N } = actor.rig.mesh.hand;
      for (const s of 'RL') {
        const ax = cross(mir(F, s), mir(N, s)), [near, far] = s === 'R' ? [1.15, 0.8] : [0.85, 0.55];
        for (const f of ['idx', 'mid', 'pin']) {
          const k = f === 'idx' && s === 'R' ? 0.75 : 1, one = B[f + '1' + s], two = B[f + '2' + s];
          put(one, slerp(Q[one], qmul(Q[B['hand' + s]], turn(ax, near * k)), g)); put(two, slerp(Q[two], qmul(Q[one], turn(ax, far * k)), g));
        }
      }
    },
    eye: [0, 1.2, 2.5],
    own(q, p, gun) { return { ...q, gy: q.gy + 1.8, gx: q.gx + 0.7, gz: q.gz + 0.1, ARx: q.ARx + 0.9, ALx: q.ALx + 0.9, ARy: q.ARy + 1.6, ALy: q.ALy + 1.6 }; },
  },
};
