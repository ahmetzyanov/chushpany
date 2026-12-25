// Дохлик — опоссум с помойки: белая острая морда, пасть нараспашку, язык набок, лохматая туша и банановая кожура на горбу.
import { min, max, abs, hypot, sin, cos, atan2, PI, clamp, mix, step, add, sub, dot, cross, norm, melt, carve, armpit, egg, cone, tuft, tufts, shag, SPIKE, flip, side, only, chain, along, curve, hairs, skeleton, paws, PISTOL, MAT } from './kit.mjs';
import { slimFeet, bodyBones, SKIN, each, rooted, tipOf, comb, dish, nakedTail, lockAt, tuftBones } from './krysa.mjs';

// ---------------------------------------------------------------- суставы

const NECK = [0, 1.0, 10.9];
const SHOULDER = [2.35, 0.1, 8.9], ELBOW = [4.15, -0.5, 6.8], WRIST = [5.75, 0.2, 4.9];
const HIP = [1.35, 0, 5.0], KNEE = [2.05, 0.5, 3.0], ANKLE = [2.1, -0.35, 0.95], BALL = [2.1, 1.75, 0.4];
const TAIL = [[0, -1.7, 4.1], [0, -3.6, 2.6], [0, -5.9, 2.0], [0, -8.0, 2.9], [0, -9.1, 5.0], [0, -8.8, 7.3], [0, -7.3, 8.5], [0, -5.9, 7.8]];
const EAR = [2.15, -0.5, 16.0], DISH = dish({ root: EAR, axis: [0.72, -0.16, 0.74], look: [0.3, 1, 0], R: 2.45, up: 2.05 });
/// Язык: из глубины рта через губу и вниз, набок. Болтается от губы.
const TONGUE = [[0.1, 4.0, 11.4], [0.45, 5.6, 11.5], [1.05, 7.2, 11.3], [1.55, 7.95, 10.5], [1.75, 8.1, 9.4], [1.7, 7.9, 8.2]];
const HAND = paws({ elbow: ELBOW, wrist: WRIST, size: 0.9 }), FEET = slimFeet({ ankle: ANKLE, ball: BALL, wide: 1.05 }), NAKED = nakedTail(TAIL, 0.72, 0.2);
const { F } = HAND;
const rig = skeleton({
  at: { hips: [0, 0, 5.4], spine: [0, -0.1, 6.6], chest: [0, -0.2, 8.0], neck: [0, 0.2, 10.0], head: NECK, ear: EAR, shoulder: SHOULDER, elbow: ELBOW, wrist: WRIST, hip: HIP, knee: KNEE, ankle: ANKLE, ball: BALL },
  hand: HAND, tail: TAIL, dangles: [{ parent: 'head', pts: [TONGUE[2], TONGUE[4], TONGUE[5]] }],
});

// ---------------------------------------------------------------- голова

const EYE = [1.6, 3.15, 14.75], EYE_R = 1.62, MID = [0, 0.6, 14.0];
const CHEEKS = each(rooted([
  [[2.8, 1.5, 14.2], [3.7, 0.8, 14.3], [4.5, -0.3, 14.2], 0.5],
  [[2.9, 1.6, 13.4], [4.0, 0.9, 13.2], [5.0, -0.1, 12.8], 0.58],
  [[2.9, 1.7, 12.6], [4.0, 1.1, 12.0], [5.0, 0.2, 11.2], 0.62],
  [[2.7, 1.8, 11.8], [3.6, 1.4, 11.0], [4.4, 0.6, 10.0], 0.6],
  [[2.1, 2.0, 11.2], [2.8, 1.8, 10.4], [3.3, 1.1, 9.4], 0.55],
  [[1.2, 2.3, 10.8], [1.6, 2.3, 9.9], [1.8, 1.8, 8.9], 0.5],
  [[2.8, 0.2, 13.8], [3.7, -0.7, 13.7], [4.5, -1.9, 13.4], 0.54],
  [[2.8, 0.2, 12.6], [3.7, -0.7, 12.1], [4.5, -1.8, 11.3], 0.58],
], MID));
/// Макушка и затылок — серые космы торчком и назад.
const CREST = [
  [[0.1, 2.3, 16.6], [0.5, 2.5, 17.8], [0.5, 1.9, 19.2], 0.42], [[-0.5, 2.0, 16.6], [-0.8, 2.0, 17.7], [-1.0, 1.2, 18.8], 0.4],
  [[0.9, 1.6, 16.6], [1.4, 1.5, 17.5], [1.7, 0.6, 18.5], 0.42], [[-1.1, 1.3, 16.6], [-1.6, 1.1, 17.4], [-2.0, 0.1, 18.2], 0.42],
  [[0.2, 0.9, 16.8], [0.3, 0.5, 18.2], [0.2, -0.8, 19.5], 0.5], [[-0.6, 0.4, 16.8], [-0.9, -0.2, 18.0], [-1.0, -1.5, 18.9], 0.48],
  [[0.8, 0, 16.7], [1.1, -0.8, 17.8], [1.3, -2.2, 18.5], 0.48], [[0.1, -1.2, 16.3], [0.1, -2.9, 15.7], [0, -4.0, 14.2], 0.56],
].map(([a, b, c, r]) => tuft(a, b, c, r, 0.07));

const bare = (x, y, z) => melt(egg(x, y, z, 0, 0.4, 14.1, 3.15, 3.4, 3.0), egg(abs(x), y, z, 1.6, 1.9, 12.7, 1.65, 2.0, 1.7), 1.1);
/// Затылок: пряди черепицей от макушки к шее.
const NAPE = shag(bare, { mid: MID, from: 0.55, to: 2.65, lift: 0.75, len: 2.7, r: 0.58, gap: 1.25, seed: 4, keep: (p) => p[1] < -0.4 && p[2] < 16.65 && DISH.ear(abs(p[0]), p[1], p[2]) > 0.3 });
/// Пасть: клин от угла щеки к носу, раскрыт вперёд; губа к углу загнута вверх — лыбится.
const JAWS = { zc: (y) => 12.25 - 0.16 * (y - 2.75) + 0.75 * step(4.8, 2.5, y), h: (y) => 0.98 * clamp((y - 2.7) / 3.1) ** 0.75 };
const mouth = (x, y, z) => max(abs(z - JAWS.zc(y)) - JAWS.h(y), 2.7 - y);
const slitOf = (ex, ez) => max(ez - 0.42 - 0.42 * ex, -ez - 1.0 + 0.1 * ex, ex - 1.5 + 0.24 * (ez - 0.4) ** 2, -ex - 1.38 + 0.3 * (ez + 0.3) ** 2);
/// Целая голова, без пасти.
const skull = (x, y, z) => {
  const a = abs(x);
  let d = egg(x, y, z, 0, 0.4, 14.1, 3.15, 3.4, 3.0);
  d = melt(d, egg(a, y, z, 1.6, 1.9, 12.7, 1.65, 2.0, 1.7), 1.1);
  d = melt(d, cone(a * 0.95, y, z, [0, 3.0, 13.55], [0, 8.6, 13.3], 1.8, 0.78), 1.1);
  d = melt(d, egg(a, y, z, 0.62, 7.0, 12.95, 0.85, 1.7, 0.72), 0.5);
  // нижняя челюсть висит
  d = melt(d, cone(x, y, z, [0, 2.4, 11.5], [0, 6.6, 10.25], 1.75, 0.78), 0.45);
  d = melt(d, hypot(a - EYE[0], y - EYE[1], z - EYE[2]) - EYE_R - 0.2, 0.4);
  d = melt(d, cone(a, y, z, [0.45, 4.75, 15.05], [2.9, 2.7, 16.2], 0.55, 0.12), 0.45);
  d = tufts(x, y, z, CHEEKS, d, 0.35);
  d = tufts(x, y, z, CREST, d, 0.3);
  d = tufts(x, y, z, NAPE, d, 0.16);
  d = melt(d, DISH.ear(a, y, z), 0.4);
  const ex = a - EYE[0], ez = z - EYE[2], ball = hypot(ex, y - EYE[1], ez), s = slitOf(ex, ez) - 0.06;
  d = carve(d, max(s, ball - EYE_R - 0.34, EYE[1] - y), 0.1);
  return max(d, min(EYE_R + 0.01 - ball, 0.1 - s, y - EYE[1] + 0.05));
};
const headIn = (x, y, z) => {
  let d = skull(x, y, z);
  if (y > 2 && z < 14.5) d = carve(d, mouth(x, y, z), 0.12);
  return melt(d, cone(x, y, z, [0, -0.4, 9.2], [0, 0.9, 12.2], 1.9, 2.0), 0.6);
};
const lipX = (y, z) => { let x = 3.4; while (x > 0 && skull(x, y, z) > 0) x -= 0.02; return x; };
/// Зубы сидят в десне по краю губы: сверху клыки, снизу колышки. [сторона, y, верхний?, длина, толщина]
const FANGS = [[3.7, 1, 0.42, 0.19], [4.35, 1, 0.55, 0.21], [5.05, 1, 0.45, 0.2], [5.75, 1, 0.5, 0.2], [6.5, 1, 0.42, 0.19], [7.5, 1, 1.25, 0.29], [4.1, 0, 0.4, 0.19], [4.8, 0, 0.45, 0.19], [5.5, 0, 0.42, 0.18], [6.3, 0, 0.8, 0.22]].flatMap(([y, up, long, r]) => {
  const z = JAWS.zc(y) + (up ? 1 : -1) * JAWS.h(y), s = up ? 1 : -1, x = max(lipX(y, z + s * 0.2) - r - 0.02, 0.2);
  const t = [[x, y, z + s * 0.25], [x + 0.03, y + 0.03, z - s * long * 0.45], [x - 0.02, y - 0.05, z - s * long]];
  return [t, t.map(flip)].map((q) => tuft(...q, r, 0.03));
});
const teeth = (x, y, z) => tufts(x, y, z, FANGS, 1e9, 0.01);
const nose = (x, y, z) => {
  const d = melt(egg(x, y, z, 0, 9.15, 13.45, 0.98, 0.74, 0.84), egg(x, y, z, 0, 8.95, 12.85, 0.5, 0.55, 0.5), 0.4);
  return carve(d, egg(abs(x), y, z, 0.42, 9.85, 13.4, 0.22, 0.4, 0.27), 0.08);
};
const eyes = (x, y, z) => hypot(abs(x) - EYE[0], y - EYE[1], z - EYE[2]) - EYE_R;
/// Язык плоский, посередине ложбинка, конец круглый.
const LICK = Array.from({ length: 31 }, (_, i) => curve(TONGUE, i / 6)), lickU = norm([0.93, -0.36, 0.04]);
const lickAt = (p) => { const [, t, c, dir] = along(p, LICK), r = sub(p, c), n = norm(cross(lickU, dir)); return [t / 6, dot(r, lickU), dot(r, n), dot(r, dir)]; };
const tongue = (x, y, z) => {
  const [t, u, n, l] = lickAt([x, y, z]), w = 0.86 * mix(1, 1.12, step(2, 4, t)) * Math.sqrt(max(1 - max((t - 4.2) / 0.8, 0) ** 2, 0.03));
  const thick = 0.27 - 0.07 * max(1 - abs(u) / 0.22, 0);
  return hypot(max(abs(u) - w + thick, 0), n + 0.12 * u * u, l) - thick;
};
const pad = (x, z) => { let y = 11; while (skull(x, y, z) > 0) y -= 0.02; return [x, y, z]; };
const ROOTS = [pad(0.95, 13.5), pad(1.15, 13.15), pad(1.0, 12.85)];
const WHISKERS = [[ROOTS[0], [3.1, 8.3, 13.75], [5.9, 8.2, 14.3]], [ROOTS[1], [3.5, 7.9, 13.2], [6.4, 7.2, 13.3]], [ROOTS[2], [3.3, 7.5, 12.6], [5.9, 6.5, 12.2]]].flatMap((w) => [w, w.map(flip)]);

// ---------------------------------------------------------------- тело: горбатая копна

const trunk = (x, y, z) => {
  let d = melt(egg(x, y, z, 0, -0.5, 8.6, 3.0, 2.6, 2.6), egg(x, y, z, 0, -0.1, 6.1, 2.95, 2.55, 2.0), 1.0);
  return melt(d, egg(x, y, z, 0, -1.7, 10.7, 2.35, 2.1, 1.9), 0.9);
};
const arm = (x, y, z) => melt(cone(x, y, z, SHOULDER, ELBOW, 1.05, 0.76), cone(x, y, z, ELBOW, add(WRIST, F, 0.1), 0.78, 0.62), 0.15);
const leg = (x, y, z) => melt(cone(x, y, z, HIP, KNEE, 1.4, 0.92), cone(x, y, z, KNEE, add(ANKLE, [0, 0, 1], 0.2), 0.88, 0.56), 0.3);
/// Банановая кожура шлёпнулась на спину: хвостик вверху, четыре широкие полосы свисают по бокам. Точка полосы — [угол вокруг спины, высота].
const HUB = [-0.12, 10.3], onBack = (a, z, h) => { const o = [sin(a), -cos(a), 0]; let r = 6; while (r > 0.5 && trunk(o[0] * r, o[1] * r - 0.4, z) > 0.62) r -= 0.02; return [o[0] * (r + h), o[1] * (r + h) - 0.4, z]; };
const PEEL = [[-1.3, 3.7], [-0.42, 4.5], [0.42, 4.2], [1.3, 3.9]].map(([f, long]) => Array.from({ length: 13 }, (_, i) => {
  const s = i / 12, t = s * long, side_ = sin(f) * (t - 0.05 * t * t), down = cos(f) * t + 0.1 * t * t * abs(sin(f));
  return onBack(HUB[0] + side_ / 3.1, HUB[1] - down, (s > 0.8 ? 3.2 * (s - 0.8) : 0) + 0.12 * sin(PI * s));
}));
const strip = (p, line) => {
  const [, t, c, dir] = along(p, line), s = t / 12, out = norm([c[0], c[1] + 0.4, 0]), up = norm(sub(out, dir.map((k) => k * dot(out, dir)))), r = sub(p, c), u = dot(r, cross(dir, up));
  return { s, u, n: dot(r, up) + 0.1 * u * u, l: dot(r, dir), wide: 1.02 * mix(0.62, 1, step(0, 0.35, s)) * Math.sqrt(max(1 - clamp((s - 0.5) / 0.52) ** 2.4, 0.004)) };
};
const lobe = (p, line) => { const { s, u, n, l, wide } = strip(p, line); return [(hypot(max(abs(u) - wide + 0.13, 0), n, l) - 0.13) * 0.9, u / wide, s, n]; };
const underPeel = (p) => PEEL.some((l) => { const { u, l: out, wide } = strip(p, l); return abs(u) < wide + 0.12 && abs(out) < 0.4; });
const STALK = tuft(onBack(HUB[0], HUB[1] - 0.1, -0.1), onBack(HUB[0] - 0.02, HUB[1] + 0.5, 0.75), onBack(HUB[0] - 0.1, HUB[1] + 1.0, 1.75), 0.42, 0.62);
const peel = (x, y, z) => {
  let d = 1e9; for (const l of PEEL) d = melt(d, lobe([x, y, z], l)[0], 0.06);
  return max(tufts(x, y, z, [STALK], d, 0.25), dot(sub([x, y, z], STALK.p[4]), norm(sub(STALK.p[4], STALK.p[3]))));
};
/// Для краски: [поперёк полосы −1…1, вдоль 0…1; испод — вдоль со знаком минус; хвостик — 2 и дальше].
const peelAux = (p) => {
  const stalk = tipOf(p, [STALK]); let b = [1e9]; for (const l of PEEL) { const q = lobe(p, l); if (q[0] < b[0]) b = q; }
  return stalk > 0.12 && b[0] > 0.04 ? [0, 2 + stalk] : [b[1], b[3] > -0.03 ? b[2] + 0.02 : -b[2] - 0.02];
};
/// Космы ярусами: корень на туше, конец — вниз и наружу. Спереди короче, сзади длиннее.
const SHAG = [];
for (let i = 0; i < 8; i++) {
  const z = 11.7 - i * 1.02, n = 12;
  for (let j = 0; j < n; j++) {
    const r1 = sin(i * 12.9 + j * 78.2), r2 = sin(i * 39.3 + j * 11.1), a = (j + (i % 2) * 0.5 + 0.18 * r1) / n * 2 * PI, o = [sin(a), cos(a), 0], front = step(0.2, 0.9, o[1]);
    if (i < 3 && o[1] > 0.45) continue;
    let r = 4; while (r > 0.2 && trunk(o[0] * r, o[1] * r - 0.4, z) > 0) r -= 0.03;
    const at = (k, h) => [o[0] * (r + k), o[1] * (r + k) - 0.4, z + h], long = mix(2.5, 1.5, front) * (1 + 0.28 * r2), out = mix(1.5, 0.75, front) * (1 + 0.35 * r1), sway = 0.45 * r2;
    const c = at(out, -long * 0.85);
    // под мышкой космы срослись бы с рукой в перепонку
    const m = at(0.45, -long * 0.35); if (arm(abs(m[0]), m[1], m[2]) < 0.55) continue;
    // под кожурой мех примят
    if (o[1] < 0.3 && [at(0, 0), m, at(out * 0.7, -long * 0.6), c].some(underPeel)) continue;
    SHAG.push(tuft(at(-0.4, 0.25), at(0.5, -long * 0.3), [c[0] + o[1] * sway, c[1] - o[0] * sway, c[2]], mix(0.72, 0.56, front) * (1 + 0.15 * r2), 0.07, SPIKE));
    SHAG.at(-1).coat = true;
  }
}
SHAG.push(...each([
  [[2.9, -0.2, 9.2], [4.1, -0.9, 9.0], [5.2, -1.5, 8.0], 0.66], [[3.2, 0.3, 8.6], [4.3, 0.1, 8.2], [5.2, -0.2, 7.0], 0.6], [[2.9, 0.6, 8.6], [3.7, 1.0, 8.0], [4.3, 1.0, 6.8], 0.55],
  [[3.4, -0.7, 7.9], [4.3, -1.5, 7.4], [5.0, -2.2, 6.3], 0.6],
  [[4.0, -0.7, 6.8], [4.5, -1.3, 6.3], [4.8, -1.8, 5.5], 0.45], [[4.8, -0.4, 5.8], [5.15, -0.85, 5.2], [5.3, -1.1, 4.5], 0.36],
  [[2.1, 0.0, 3.1], [2.65, -0.4, 2.6], [2.95, -0.8, 1.9], 0.42], [[2.0, -0.2, 2.7], [2.0, -0.9, 2.2], [2.05, -1.4, 1.5], 0.4],
]));
const PIT = armpit({ trunk: (x, y, z) => min(trunk(x, y, z), leg(x, y, z)), arm, shoulder: SHOULDER, elbow: ELBOW, wide: 0.45, from: [-0.9, 0.7] });
const body = (x, y, z) => {
  const a = abs(x);
  let d = melt(trunk(x, y, z), arm(a, y, z), 0.5);
  d = melt(d, melt(leg(x, y, z), leg(-x, y, z), 0.3), 0.5);
  return PIT.slit(tufts(x, y, z, SHAG, d, 0.22), x, y, z);
};
const skinW = bodyBones({ trunk, arm, pit: PIT, shoulder: SHOULDER, elbow: ELBOW, wrist: WRIST, hip: HIP, knee: KNEE, ankle: ANKLE, low: [4.9, 3.4], neck: [10.6, 12.2] });
const bareAt = (p) => { const q = [abs(p[0]), p[1], p[2]]; return min(trunk(...p), arm(...q), leg(...q)); }, lock = (p) => lockAt(p, SHAG, bareAt);
const coat = (r) => chain(r, ['hips', 'spine', 'chest'], [[0, 0, 5.9], [0, 0, 7.5]], [[0, 0, 1], [0, 0, 1]], [0.8, 0.9]), bodyW = tuftBones({ list: SHAG, base: bareAt, skin: skinW, pit: PIT, coat });
/// Чёрные рукава и штаны: 0 — серый мех, 1 — чёрный.
const sooty = (p) => {
  const q = [abs(p[0]), p[1], p[2]], t = along(q, [SHOULDER, ELBOW, WRIST])[1], on = lock(p);
  return (on?.[0].coat ? 1 - on[1] : 1) * max(step(0.95, 1.2, t) * step(-0.3, 0.2, trunk(...q) - arm(...q)), step(4.3, 3.7, p[2]) * step(0.35, 0.05, min(leg(...q), 1)));
};

// ---------------------------------------------------------------- части

const M = { FUR: 0, BODY: 1, HAND: 2, FOOT: 3, TAIL: 4, NOSE: 5, TONGUE: 6, PEEL: 7, FANG: 8 };
const HAIR = CHEEKS.concat(CREST, NAPE);
const headW = (p) => {
  const e = DISH.bones(p), n = step(12.2, 10.2, p[2]) * step(3.4, 2.2, hypot(p[0], p[1] + 0.3));
  return [['ear' + side(p), e], ['neck', n * (1 - e)], ['head', (1 - n) * (1 - e)]];
};
const headFlow = (p) => DISH.flow(p) ?? comb(p, HAIR, norm(sub(p, [0, 11, 13.2])), 0.35);
const bodyFlow = (p) => {
  const q = [abs(p[0]), p[1], p[2]], s = Math.sign(p[0]) || 1;
  let v = [0, -0.2, -1];
  if (arm(...q) < trunk(...q)) { const d = along(q, [SHOULDER, ELBOW, WRIST])[3]; v = [d[0] * s, d[1], d[2]]; }
  return comb(p, SHAG, v, 0.3);
};
const tongueW = (p) => { const t = lickAt(p)[0], a = step(1.7, 2.6, t), b = step(3.4, 4.3, t); return [['head', 1 - a], ['end0a', a * (1 - b)], ['end0b', a * b]]; };
const CLAWS = HAND.claws(0.55, 0.11).concat(FEET.claws(0.6, 0.12));
const parts = [
  { name: 'голова', mat: M.FUR, head: true, sdf: headIn, lo: [-7.6, -6, 7.2], hi: [7.6, 9.6, 21], cell: 0.16, bones: headW, flow: headFlow, aux: (p) => [0, DISH.isEar(p) ? 0 : tipOf(p, HAIR)] },
  { name: 'нос', mat: M.NOSE, head: true, sdf: nose, lo: [-1.2, 8, 12], hi: [1.2, 10.2, 14.6], cell: 0.09, bones: only('head') },
  { name: 'глаза', mat: MAT.EYE, head: true, sdf: eyes, lo: [-3.5, 1.4, 12.9], hi: [3.5, 5, 16.6], cell: 0.24, bones: only('head') },
  { name: 'зубы', mat: M.FANG, head: true, sdf: teeth, lo: [-2.6, 3.2, 10], hi: [2.6, 8, 13.6], cell: 0.08, bones: only('head') },
  { name: 'язык', mat: M.TONGUE, head: true, sdf: tongue, lo: [-1.2, 3.6, 7.4], hi: [3, 8.9, 12.8], cell: 0.11, bones: tongueW, aux: (p) => lickAt(p).slice(0, 2) },
  { name: 'усы', mat: MAT.WHISKER, head: true, thin: true, tiny: true, mesh: () => hairs(WHISKERS, 0.055), bones: only('head') },
  { name: 'тело', mat: M.BODY, sdf: body, lo: [-7, -6.6, 0.7], hi: [7, 4.4, 13.4], cell: 0.165, bones: bodyW, flow: bodyFlow, aux: (p) => [tipOf(p, SHAG), sooty(p)] },
  { name: 'кожура', mat: M.PEEL, sdf: peel, lo: [-6, -8.4, 4.6], hi: [6, 2, 13.4], cell: 0.1, bones: coat, aux: peelAux },
  { name: 'кисть', mat: M.HAND, sdf: HAND.sdf, lo: [4.5, -2.0, 1.2], hi: [9, 2.7, 5.8], cell: 0.12, bones: HAND.bones, twin: true, flow: () => F, aux: HAND.local },
  { name: 'ступня', mat: M.FOOT, sdf: FEET.sdf, lo: [0.4, -2, -0.3], hi: [3.9, 4.2, 2.6], cell: 0.13, bones: FEET.bones, twin: true, flow: () => [0, 1, 0] },
  { name: 'когти', mat: MAT.CLAW, tiny: true, sdf: (x, y, z) => tufts(x, y, z, CLAWS, 1e9, 0.01), lo: [0.7, -1.6, 0], hi: [9.2, 4.4, 4.2], cell: 0.08, bones: (p) => (p[2] < 1 && p[1] > 1.8 && p[0] < 3.8 ? [['toeR', 1]] : HAND.bones(p)), twin: true },
  { name: 'хвост', mat: M.TAIL, sdf: NAKED.sdf, lo: [-1, -10.4, 1], hi: [1, 0, 9.6], cell: 0.13, bones: NAKED.bones, flow: NAKED.flow, aux: (p) => [NAKED.at(p), 0] },
  ...PISTOL,
];

// ---------------------------------------------------------------- краска

const v3 = (p) => `vec3(${p.map((c) => c.toFixed(3))})`;
const glsl = {
  common: DISH.glsl + `
const vec3 EYE=${v3(EYE)};
/// Пасть: меньше нуля — внутри.
float mouth(vec3 p){float zc=12.25-.16*(p.y-2.75)+.75*(1.-smoothstep(2.5,4.8,p.y)),w=.98*pow(clamp((p.y-2.7)/3.1,0.,1.),.75);return max(abs(p.z-zc)-w,2.7-p.y);}
float slit(vec3 p){float x=abs(p.x)-EYE.x,z=p.z-EYE.z;return max(max(z-.42-.42*x,-z-1.+.1*x),max(x-1.5+.24*(z-.4)*(z-.4),-x-1.38+.3*(z+.3)*(z+.3)));}
`,
  furry: [0, 1],
  pen: `float pen(vec3 r,int m,float w){if(m==2||m==3||m==4)w*=.85;if(m==8)w*=.55;if(m==6||m==7)w*=.8;
 if(m==0){w*=ss(1.65,2.25,length(vec3(abs(r.x),r.yz)-EYE));if(r.y>2.6&&r.z<14.)w*=ss(-.02,.3,mouth(r));if(r.y>2.&&r.z>14.4&&r.z<17.2)w*=ss(.5,1.1,abs(r.x));}
 return w;}`,
  paint: SKIN + `
void head(){coat(12.,5.);vec3 p=q;float x=abs(p.x),e=(h-.5)*.6;vec4 e4=dish(p);
 // белая маска; макушка, затылок и шея серые, ото лба чёрный клин
 float white=ss(-.35,.35,p.y-.1+e+.35*(p.z-14.)*step(14.,p.z)*-1.2)*ss(17.2,16.3,p.z+e)*ss(9.2,10.2,p.z+e);
 white=max(white,ss(2.2,3.4,p.y+e));
 vec3 grey=mix(C(0x8d8482),C(0x5d5757),ss(15.,18.5,p.z+e));c=mix(grey,C(0xf2e8d6),white);
 c=mix(c,C(0xdccdb8),white*ss(12.6,11.2,p.z+e)*.7);c=mix(c,C(0xe9c9b8),white*ss(6.6,8.6,p.y)*.6);
 c=mix(c,C(0x2b2627),cut(.5+(p.z-15.6)*.42+e*.7-x)*ss(15.4,16.,p.z)*step(.5,p.y)*(1.-e4.w));
 // ухо: чёрная бархатная чаша, розовый край
 if(e4.w>.5){float w=e4.x-.18-.03*sin(e4.y*2.3+1.),in_=cut(w)*step(0.,e4.z),edge=cut(e4.z+.05)*(1.-in_);
  c=mix(mix(C(0x3a3334),C(0x2a2526),ss(.3,.7,n1)),mix(C(0x4d4546),C(0x262122),ss(.75,.2,e4.x+.3*(n1-.5))),in_);
  if(edge>.5){fur=false;h=.5;c=mix(C(0xd57c74),C(0xeb9a8e),ss(.2,.8,n2));}ink=max(ink,line(w,.016)*step(0.,e4.z)*.9);}
 float near=length(vec3(x,p.yz)-EYE),s=slit(p),front=ss(EYE.y-.2,EYE.y+.5,p.y);
 vec3 roots[3]=vec3[3](${ROOTS.map(v3)});for(int i=0;i<3;i++)ink=max(ink,1.-ss(.07,.11,length(vec3(x,p.yz)-roots[i])));
 // синяк вокруг глаза, чистая кромка, злая бровь
 c=mix(c,C(0x8f7f86),ss(.62,.05,s+e*.4)*front*.75*ss(3.,2.1,near));
 float top=p.z-EYE.z-.42-.42*(x-EYE.x),ex=x-EYE.x;
 if(p.y>EYE.y)ink=max(ink,max((1.-ss(.08,.13,s))*ss(2.7,2.5,near),ss(2.75,2.55,near)*(1.-cut(top-.46+.16*ex+.14*(h-.5)))*cut(top)*step(-1.75,ex)*step(ex,1.7)));
 // пасть: розовая губа, внутри темно
 float m=mouth(p);if(p.y>2.5&&p.z<14.3&&p.z>9.){bool inside=m<.07;if(inside){fur=false;h=.5;c=mix(C(0x4a1a1e),C(0x1f0c10),ss(-.1,-.55,m));soft=.3;foldK=.3;}
  else{c=mix(c,C(0xd9857b),ss(.22,.1,m)*.9);ink=max(ink,line(m-.1,.045));}}
 // улыбка заходит на щёку
 ink=max(ink,line(p.z-13.-.7*(2.75-p.y),.085)*step(1.8,p.y)*step(p.y,2.8)*step(1.6,x));
 if(e4.w<.5){float tip=aux.y+(h-.5)*.3;c*=mix(.74,1.,ss(.02,.35,tip+step(aux.y,.001)));c=mix(c,mix(C(0xc9beb6),C(0xfff6e6),white),ss(.45,.85,tip)*.7);}
 if(fur)strands();rimK=ss(1.9,2.6,near)*.9*(e4.w>.5?.25:1.)*mix(1.,.2,ss(2.5,4.5,p.y));rimT=.1;fold=vec2(.2,.46);foldH=0.;}
bool paint(){
 if(mat==0)head();
 else if(mat==1){coat(12.,5.);float e=(h-.5)*.6,black=cut(aux.y-.5+e*.5);
  c=mix(C(0x9d9492),C(0x7b7372),ss(.4,-1.6,q.y+e));float tip=aux.x+(h-.5)*.3;
  c*=mix(.72,1.,ss(.02,.35,tip+step(aux.x,.001)));c=mix(c,C(0xcfc5bd),ss(.45,.9,tip)*.8);
  c=mix(c,mix(C(0x363031),C(0x4d4546),ss(.5,.9,h)),black);strands();rimT=.1;fold=vec2(.2,.46);foldH=0.;}
 else if(mat==2)palmy(C(0xe8968a),C(0xbd655f),C(0xf4b8aa),.9);
 else if(mat==3){bare(C(0xe8968a),C(0xbf6962));ink=max(ink,line(fract(q.y*1.1+.2*n1)-.5,.03)*ss(1.4,1.8,q.y)*ss(3.,2.4,q.y)*step(.5,q.z)*.5);c=mix(c,C(0x9c5350),ss(.14,.05,q.z));}
 else if(mat==4)ringy(C(0xe59088),C(0xb9625e));
 else if(mat==5){bare(C(0xee8d88),C(0xcf6160));gloss=.9;c=mix(c,C(0x5a2426),ss(.5,.2,length((vec2(abs(q.x)-.42,q.z-13.4))/vec2(1.,1.25)))*step(9.4,q.y)*.75);}
 else if(mat==6){c=mix(C(0xe06a72),C(0xc04a56),ss(2.5,.5,aux.x))*(.92+.16*n1);ink=max(ink,line(aux.y,.05)*ss(1.4,2.4,aux.x)*ss(4.6,3.9,aux.x)*.7*step(.35,n1+.2));gloss=.75;soft=.15;ridge=1.;}
 else if(mat==7){ // кожура: снаружи жёлтая, вдоль полосы рёбра, к концу и хвостику бурая, испод бледный
  float t=abs(aux.y),u=aux.x;c=mix(C(0xf7c92f),C(0xe3a51f),ss(.35,.8,n1));
  if(aux.y>2.){c=mix(C(0xc9a02c),C(0x7a6a2a),ss(2.1,2.6,aux.y));c=mix(c,C(0x3d2a16),cut(aux.y-2.86));}
  else{c=mix(c,C(0x5a3315),cut(noise(q*1.9+3.)-.74)*.85);c=mix(c,C(0x4a2c14),ss(.9,1.,t+.05*(n1-.5)));c=mix(c,C(0xd9b03a),ss(.1,0.,t)*.6);
   ink=max(ink,line(abs(u)-.36,.035)*.65*ss(.1,.25,t)*ss(.95,.8,t));if(aux.y<0.)c=mix(C(0xf8ebc0),C(0xe8cf8a),ss(.3,.8,n1));}
  gloss=.4;ridge=1.2;soft=.12;}
 else if(mat==8){c=C(0xfff3d6)*mix(.93,1.,n1);gloss=.5;soft=.1;foldK=.4;}
 else if(mat==20){ink=ss(-.09,-.05,slit(q));eye(EYE,.32+.38*(abs(q.x)-EYE.x),-1.,.36,.3,C(0x3a2a22),C(0x1c1412),C(0xb9a8a4));}
 else return false;
 return true;}`,
};

export default {
  key: 'opossum', name: 'Дохлик', alt: 'Опоссум Дохлик', rig, parts, glsl,
  page: {
    face: 14.2, mid: 9, pace: { walk: { cycle: 1.16, reach: 3.5, stance: 0.62 } },
    moves: {
      idle(t) { const p = idle(t), s = sin(t * 1.1); return { ...p, hx: s * 0.35, hr: s * 0.06, gr: 0.1 - s * 0.09, gp: p.gp - 0.03, ARz: p.ARz - 0.3, ALz: p.ALz - 0.5, cR: 0.7, cL: 0.7, lid: 0.1 + 0.1 * step(0.2, 0.9, sin(t * 0.7)) }; },
      // бредёт, шатаясь: корпус валится через раз сильнее
      walk(ph, a) { const p = walk(ph), s = sin(ph * TAU + 0.15), w = 1 + 0.5 * sin(a.t * 1.3); return { ...p, hx: p.hx * 1.5 * w, hr: p.hr + s * 0.07 * w, sr: p.sr * 1.25, gr: 0.08 - s * 0.12 * w, hz: p.hz - 0.15, ARx: p.ARx + 1.0, ALx: p.ALx + 1.0, ARy: p.ARy + 0.4, ALy: p.ALy + 0.4, cR: 0.3, cL: 0.3, wR: 0.5, wL: 0.5 }; },
      run(ph) { const p = run(ph); return { ...p, ARx: p.ARx + 0.9, ALx: p.ALx + 0.9, ARy: p.ARy + 0.5, ALy: p.ALy + 0.5 }; },
      // притворился дохлым: обмяк, глаза прикрыты, изредка подглядывает
      crouch(t, ph, move) {
        const p = crouch(t, ph, move), dead = 1 - move, peek = step(0.86, 0.96, sin(t * 1.1 + 2.6));
        const limp = { ...p, hz: -3.0, hp: -0.24, hr: 0.1, sp: -0.62, sr: 0.12, sw: 0.1, gp: -0.34 + peek * 0.16, gr: 0.42 - peek * 0.12, gw: 0.12, er: -0.25, ex: 0.3 * peek, lid: 0.86 - peek * 0.5, tu: 0.85, tp: -0.35, tw: 0.3,
          ARx: 1.5, ARy: 2.2, ARz: -4.4, ALx: 1.3, ALy: 2.6, ALz: -4.4, pRz: 0.1, pLz: 0.1, cR: 0.35, cL: 0.4, wR: 0.9, wL: 0.9 };
        return blend({ ...p, lid: 0.45 }, limp, dead);
      },
    },
    tune(p) { return { ...p, sp: p.sp - 0.13, gp: p.gp + 0.02, hz: p.hz - 0.1, gz: p.gz - 1 }; },
    /// Язык висит отвесно, как ни держи голову; на бегу его сдувает и треплет.
    drive(put, { Q, B, p, d }) {
      const e = d.ends[0], swing = sin(d.t * 2.6) * 0.07 * p.tw, a = clamp(-p.gp * 0.75 + e[0] * 1.7, -0.9, 0.8), r = clamp(-p.gr * 0.7 - d.hv[0] * 0.05 + swing, -0.7, 0.7);
      put(B.end0a, qmul(Q[B.head], euler(a, r, 0)));
      put(B.end0b, qmul(Q[B.end0a], euler(e[0] * 0.8 + e[2] * 1.2, swing + e[3] * 0.5, 0)));
    },
    own(q, p, gun) { const low = p.ARz < -3.6 ? 1.1 : 0; return { ...q, ARz: q.ARz + low, ALz: q.ALz + low, gz: q.gz + 0.5, gy: q.gy + 1.5, gx: q.gx + 0.25, ARx: q.ARx + 0.5, ALx: q.ALx + 0.5, ARy: q.ARy + 0.5, ALy: q.ALy + 0.5 }; },
  },
};
