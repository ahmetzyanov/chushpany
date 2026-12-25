// Сёма — крыса из подвала: тощий и сутулый, уши-локаторы, резцы из-под губы, жёлтая майка, голый хвост крюком.
import { min, max, abs, hypot, sin, cos, exp, atan2, PI, clamp, mix, step, add, sub, dot, cross, norm, melt, carve, egg, cone, tuft, tufts, shag, box, flip, side, only, bend, chain, along, curve, hairs, skeleton, paws, feet, tails, PISTOL, MAT } from './kit.mjs';

const v3 = (p) => `vec3(${p.map((c) => c.toFixed(3))})`;
/// Ступня тощая и длинная: пятка, плюсна, четыре пальца врозь.
export function slimFeet({ ankle, ball, wide = 1, long = 1, thick = 0.5 }) {
  const toes = [-0.95, -0.34, 0.3, 0.9].map((x, i) => ({ a: [x * 0.72 * wide, 1.5 * long, 0.45], b: [x * 1.12 * wide, [2.75, 3.2, 3.15, 2.65][i] * long, 0.32] }));
  const sdf = (x, y, z) => {
    const u = x - ankle[0];
    let d = melt(egg(u, y, z, 0, -0.5, 0.58, 0.7 * wide, 0.85, 0.62), egg(u, y, z, 0.02, 0.85, 0.5, 0.92 * wide, 1.6 * long, 0.52), 0.5);
    d = melt(d, cone(u, y, z, [0, -0.35, 1.7], [0, -0.3, 0.7], thick, thick + 0.12), 0.4);
    let g = 1e9;
    for (const t of toes) g = melt(g, cone(u, y, z, t.a, t.b, 0.36, 0.32), 0.05);
    return -melt(-melt(d, g, 0.2), z, 0.15);
  };
  const bones = (p) => { const a = step(1.7, 0.9, p[2]), t = step(-0.35, 0.45, p[1] - ball[1]); return [['shinR', 1 - a], ['footR', a * (1 - t)], ['toeR', a * t]]; };
  const claws = (long_ = 1, r = 0.14) => toes.map(({ b }) => tuft([ankle[0] + b[0], b[1] + 0.12, 0.42], [ankle[0] + b[0] * 1.02, b[1] + 0.12 + 0.3 * long_, 0.4], [ankle[0] + b[0] * 1.05, b[1] + 0.12 + 0.62 * long_, 0.22], r));
  return { sdf, bones, claws };
}

// ---------------------------------------------------------------- общее с Дохликом и Очкариком

/// Основание клока прячется в голову, иначе торчит кружком.
export const each = (list) => list.flatMap(([a, b, c, r]) => [tuft(a, b, c, r, 0.07), tuft(flip(a), flip(b), flip(c), r, 0.07)]);
export const rooted = (list, to, k = 0.8) => list.map(([a, b, c, r]) => [add(to, sub(a, to), k), b, c, r]);
/// Далеко ли до кончика клока: 0 — у корня или на теле, 1 — остриё. Кончики светлее.
export const tipOf = (p, list) => {
  let near = 0.25, tip = 0;
  for (const s of list) { if (hypot(...sub(p, s.mid)) > s.far + 0.3) continue; for (let i = 0; i < 4; i++) { const ab = sub(s.p[i + 1], s.p[i]), h = clamp(dot(sub(p, s.p[i]), ab) / dot(ab, ab)), d = hypot(...sub(p, add(s.p[i], ab, h))) - mix(s.w[i], s.w[i + 1], h); if (d < near) { near = d; tip = (i + h) / 4; } } }
  return tip;
};
/// Мех на клоках лежит вдоль клока, в остальном — по `v`.
export const comb = (p, list, v, near) => {
  for (const s of list) { if (hypot(...sub(p, s.mid)) > s.far + near) continue; for (let i = 0; i < 4; i++) { const d = cone(...p, s.p[i], s.p[i + 1], s.w[i], s.w[i + 1]); if (d < near) { near = d; v = norm(sub(s.p[i + 1], s.p[i])); } } }
  return v;
};
/// На каком клоке точка и насколько она уже не на теле (`base` — тело без клоков); null — на самом теле.
export const lockAt = (p, list, base) => {
  const d0 = base(p);
  if (d0 < 0.05) return null;
  let near = 0.3, best = null;
  for (const s of list) { if (hypot(...sub(p, s.mid)) > s.far + near) continue; for (let i = 0; i < 4; i++) { const d = cone(...p, s.p[i], s.p[i + 1], s.w[i], s.w[i + 1]); if (d < near) { near = d; best = s; } } }
  return best && [best, step(0.05, 0.35, d0)];
};
/// Клок целиком держится за свой корень, иначе рука и бедро растягивают его в нитку. Клоки с пометкой `coat` гнутся вместе со спиной, по весам `coat`.
export const tuftBones = ({ list, base, skin, pit, coat }) => (p) => {
  const on = lockAt(p, list, base), own = skin(p);
  if (!on) return own;
  const [s, k] = on, sum = {}, arm = (p) => pit ? pit.share([abs(p[0]), p[1], p[2]]) : 0, root = arm(s.p[1]);
  // щель отрезала кончик клока: он уже на другой стороне. А на самом плече клоки тянутся вместе с кожей
  if (arm(p) > 0.5 !== root > 0.5 || root > 0.02 && root < 0.98) return own;
  for (const [n, v] of own) sum[n] = (sum[n] ?? 0) + v * (1 - k);
  for (const [n, v] of (s.coat ? coat(p) : skin(s.p[1]))) sum[n] = (sum[n] ?? 0) + v * k;
  return Object.entries(sum);
};
/// Ухо — тарелка: ось вверх и вбок, чаша смотрит вперёд. `R` — радиус, `up` — от корня до середины.
export const dish = ({ root, axis, look = [0.2, 1, 0], R, up }) => {
  const A = norm(axis), N = norm(sub(look, A.map((c) => c * dot(look, A)))), S = cross(A, N), mid = add(root, A, up);
  /// Место на тарелке: [доля радиуса, вверх, вбок, перед дном чаши].
  const plate = (x, y, z) => { const p = sub([x, y, z], mid), t = dot(p, A), s = dot(p, S), r = hypot(t / 1.04, s) / R; return [r, t, s, dot(p, N) - 0.3 * R * min(r * r, 1.3) + 0.22 * R]; };
  const ear = (x, y, z) => {
    const [r, t, , n] = plate(x, y, z), w = 0.2 + 0.16 * clamp(1 - (t / R + 1) * 1.1);
    return melt((hypot(max((r - 1) * R + w, 0), n) - w) * 0.86, cone(x, y, z, add(add(root, A, -0.8), N, -0.5), add(add(root, A, 0.9), N, -0.45), 0.95, 0.4), 0.4);
  };
  const up_ = (a) => dot(sub(a, root), A), on = (a) => ear(...a) < 0.25 && up_(a) > 0.2;
  return {
    plate, ear, axis: A,
    bones: (p) => { const a = [abs(p[0]), p[1], p[2]]; return step(-0.2, 1.3, up_(a)) * step(0.9, 0.1, max(ear(...a), 0)); },
    flow: (p) => { const a = [abs(p[0]), p[1], p[2]]; if (ear(...a) > 0.2 || up_(a) < 0.6) return null; const e = sub(a, add(root, A, -0.5)); return norm([Math.sign(p[0]) * e[0], e[1], e[2]]); },
    isEar: (p) => { const a = [abs(p[0]), p[1], p[2]]; return on(a); },
    /// Для краски: [до края чаши (доля радиуса), угол, перед дном (+) или снаружи (−), ухо ли]. По точке, а не по вершинам: край выходит ровным мазком.
    glsl: `
vec4 dish(vec3 p){p.x=abs(p.x);p-=${v3(mid)};float t=dot(p,${v3(A)}),s=dot(p,${v3(S)}),r=length(vec2(t/1.04,s))/${R.toFixed(3)};
 float d=dot(p,${v3(N)})-.3*${R.toFixed(3)}*min(r*r,1.3)+.22*${R.toFixed(3)};return vec4(1.-r,atan(s,t+.95*${R.toFixed(3)}),d,step(r,1.1)*step(abs(d),.62)*step(.3,t+${up.toFixed(3)}));}
`,
  };
};
/// Место вдоль хвоста и веса по нему: плоскости из общего набора цепляют загнутый крюком конец за чужие кости.
export const coil = (pts, last = pts.length - 1.4) => {
  const n = pts.length - 1, line = Array.from({ length: 81 }, (_, i) => curve(pts, i / 80 * last)), at = (p) => along(p, line)[1] / 80 * last, K = Array.from({ length: n }, (_, i) => i || 0.05);
  return { at, bones: (p) => chain([at(p), 0, 0], ['hips', ...K.map((_, i) => 'tail' + i)], K.map((k) => [k, 0, 0]), K.map(() => [1, 0, 0]), K.map((_, i) => (i ? 0.42 : 0.05))) };
};
/// Голый хвост: сужается от `r0` к `r1`.
export const nakedTail = (pts, r0, r1) => {
  const last = pts.length - 1.4, line = Array.from({ length: 41 }, (_, i) => ({ p: curve(pts, i / 40 * last), r: mix(r0, r1, (i / 40) ** 0.85) })), C = coil(pts);
  return { ...C, sdf: (x, y, z) => { let d = 1e9; for (let i = 0; i < 40; i++) d = min(d, cone(x, y, z, line[i].p, line[i + 1].p, line[i].r, line[i + 1].r)); return d; }, flow: tails(pts).flow };
};

/// Веса голого тела: туловище — позвоночник и шея, руки и ноги — по своим цепочкам.
export const bodyBones = ({ trunk, arm, shoulder, elbow, wrist, hip, knee, ankle, pit, low = [5.6, 3.9], neck = [9.4, 10.6] }) => (p) => {
  const q = [abs(p[0]), p[1], p[2]], s = side(p), out = norm(sub(elbow, shoulder));
  const a = pit ? pit.share(q) : step(-0.4, 0.5, trunk(...q) - arm(...q)) * step(-0.9, 0.7, dot(sub(q, shoulder), out));
  const l = (1 - a) * step(low[0], low[1], p[2] - 0.12 * q[0]), right = step(-0.45, 0.45, p[0]), up = step(neck[0], neck[1], p[2]);
  const t = (1 - a - l);
  return [
    ...chain(p, ['hips', 'spine', 'chest'], [[0, 0, 5.9], [0, 0, 7.5]], [[0, 0, 1], [0, 0, 1]], [0.8, 0.9]).map(([n, w]) => [n, w * t * (1 - up)]), ['neck', t * up],
    ...chain(q, ['arm' + s, 'fore' + s], [elbow], [bend(shoulder, elbow, wrist)], [0.5]).map(([n, w]) => [n, w * a]),
    ...chain(q, ['thigh', 'shin'], [knee], [bend(hip, knee, ankle)], [0.6]).flatMap(([n, w]) => [[n + 'R', w * l * right], [n + 'L', w * l * (1 - right)]]),
  ];
};

// ---------------------------------------------------------------- суставы

const NECK = [0, 0.75, 10.5];
const SHOULDER = [2.0, -0.15, 9.0], ELBOW = [3.95, -0.6, 6.95], WRIST = [5.6, 0.1, 5.0];
const HIP = [1.15, 0, 5.2], KNEE = [1.95, 0.55, 3.1], ANKLE = [2.0, -0.35, 0.95], BALL = [2.0, 1.75, 0.4];
const EAR = [2.35, -0.35, 16.2], DISH = dish({ root: EAR, axis: [0.7, -0.12, 0.78], R: 3.35, up: 2.75 });
const TAIL = [[0, -1.2, 5.0], [0, -3.1, 3.5], [0, -5.4, 2.7], [0, -7.5, 3.7], [0, -8.4, 6.1], [0, -7.7, 8.8], [0, -7.5, 11.4], [0, -9.2, 13.4]];
const HAND = paws({ elbow: ELBOW, wrist: WRIST, size: 0.92 }), FEET = slimFeet({ ankle: ANKLE, ball: BALL });
const { F } = HAND;
const rig = skeleton({
  at: { hips: [0, 0, 5.4], spine: [0, 0, 6.5], chest: [0, -0.1, 7.8], neck: [0, 0.1, 9.6], head: NECK, ear: EAR, shoulder: SHOULDER, elbow: ELBOW, wrist: WRIST, hip: HIP, knee: KNEE, ankle: ANKLE, ball: BALL },
  hand: HAND, tail: TAIL,
});

// ---------------------------------------------------------------- голова

const EYE = [1.7, 2.95, 14.65], EYE_R = 1.68, MID = [0, 0.6, 14.0];
const CHEEKS = each(rooted([
  [[2.9, 1.2, 14.0], [3.8, 0.5, 14.0], [4.6, -0.5, 13.9], 0.44],
  [[3.0, 1.5, 13.2], [4.0, 0.9, 13.0], [4.9, 0.0, 12.6], 0.5],
  [[2.9, 1.7, 12.5], [3.8, 1.3, 12.0], [4.5, 0.6, 11.3], 0.5],
  [[2.5, 2.0, 11.9], [3.1, 1.8, 11.4], [3.6, 1.2, 10.8], 0.42],
  [[2.9, 0.0, 13.7], [3.8, -0.8, 13.5], [4.6, -1.9, 13.2], 0.5],
  [[2.8, 0.0, 12.8], [3.6, -0.7, 12.4], [4.3, -1.6, 11.8], 0.52],
  [[2.3, 0.2, 12.0], [2.9, -0.3, 11.5], [3.3, -0.9, 10.9], 0.44],
], MID));
const CREST = [
  tuft([0.15, 2.2, 16.4], [0.5, 2.1, 17.6], [0.35, 1.2, 18.9], 0.46),
  tuft([-0.45, 1.8, 16.4], [-0.75, 1.6, 17.7], [-0.8, 0.5, 18.9], 0.44),
  tuft([0.95, 1.5, 16.5], [1.5, 1.3, 17.4], [1.8, 0.2, 18.3], 0.42),
  tuft([-1.2, 1.2, 16.5], [-1.7, 1.0, 17.3], [-2.0, -0.1, 18.1], 0.42),
  tuft([0.2, 0.7, 16.7], [0.4, 0.2, 18.1], [0.5, -1.2, 19.1], 0.5),
  tuft([-0.6, 0.3, 16.7], [-0.9, -0.4, 17.9], [-1.0, -1.8, 18.7], 0.48),
  tuft([0.8, -0.3, 16.6], [1.1, -1.2, 17.6], [1.2, -2.7, 18.1], 0.48),
  tuft([0, -0.8, 16.6], [0, -2.0, 17.7], [0.1, -3.6, 18.1], 0.52),
];
const EAR_IN = each([
  [[2.2, 0.5, 15.7], [2.7, 1.1, 16.6], [3.3, 1.05, 17.7], 0.34],
  [[2.5, 0.5, 15.4], [3.2, 1.15, 16.1], [4.1, 1.1, 16.9], 0.34],
]);
const { ear } = DISH;
const bare = (x, y, z) => melt(egg(x, y, z, 0, 0.35, 14.05, 3.3, 3.4, 3.05), egg(abs(x), y, z, 1.75, 1.7, 12.75, 1.7, 2.1, 1.6), 1.2);
/// Затылок: пряди черепицей от макушки к шее.
const NAPE = shag(bare, { mid: MID, from: 0.55, to: 2.6, lift: 0.55, len: 2.3, r: 0.52, gap: 1.12, keep: (p) => p[1] < -0.6 && ear(abs(p[0]), p[1], p[2]) > 0.3 });

/// Рот — одна линия: от угла щеки под глазом вниз вдоль морды и до резцов. Справа раскрыт шире: ухмылка кривая.
const LIPS = { zc: (y) => 11.72 + 1.15 * step(5.4, 2.3, y), h: (x, y) => 0.5 * mix(0.55, 1, step(-0.6, 0.6, x)) * clamp((y - 2.45) / 1.9) ** 0.6 };
const mouth = (x, y, z) => max(abs(z - LIPS.zc(y)) - LIPS.h(x, y), 2.45 - y);
const slitOf = (ex, ez) => max(ez - 0.34 - 0.46 * ex, -ez - 0.98 + 0.08 * ex, ex - 1.54 + 0.24 * (ez - 0.4) ** 2, -ex - 1.36 + 0.3 * (ez + 0.35) ** 2);
const skull = (x, y, z) => {
  const a = abs(x);
  let d = egg(x, y, z, 0, 0.35, 14.05, 3.3, 3.4, 3.05);
  d = melt(d, egg(a, y, z, 1.75, 1.7, 12.75, 1.7, 2.1, 1.6), 1.2);
  d = melt(d, cone(a * 0.95, y, z, [0, 2.9, 13.4], [0, 8.0, 13.05], 1.95, 0.86), 1.2);
  d = melt(d, egg(a, y, z, 0.74, 6.5, 12.65, 0.95, 1.7, 0.78), 0.5);
  d = melt(d, cone(x, y, z, [0, 2.0, 11.7], [0, 5.5, 10.8], 1.45, 0.62), 0.4);
  // веки и сведённые брови
  d = melt(d, hypot(a - EYE[0], y - EYE[1], z - EYE[2]) - EYE_R - 0.2, 0.4);
  d = melt(d, cone(a, y, z, [0.4, 4.6, 14.9], [3.0, 2.5, 16.1], 0.62, 0.12), 0.5);
  d = tufts(x, y, z, CHEEKS, d, 0.35);
  d = tufts(x, y, z, CREST, d, 0.3);
  d = tufts(x, y, z, NAPE, d, 0.16);
  d = melt(d, ear(a, y, z), 0.4);
  d = tufts(x, y, z, EAR_IN, d, 0.15);
  // разрез чуть шире нарисованного: чистый край глазу рисует тушь на самом глазу. Полость — только за разрезом, иначе веко тоньше ячейки
  const ex = a - EYE[0], ez = z - EYE[2], ball = hypot(ex, y - EYE[1], ez), s = slitOf(ex, ez) - 0.06;
  d = carve(d, max(s, ball - EYE_R - 0.34, EYE[1] - y), 0.1);
  return max(d, min(EYE_R + 0.01 - ball, 0.1 - s, y - EYE[1] + 0.05));
};
const headIn = (x, y, z) => {
  let d = skull(x, y, z);
  if (y > 2 && z < 14 && d > -1.2 && d < 1) d = carve(d, max(mouth(x, y, z), -0.65 - d), 0.1);
  // шея — тоже голова: его глазами её не видно
  return melt(d, cone(x, y, z, [0, -0.1, 9.0], [0, 0.9, 11.6], 1.2, 1.25), 0.4);
};
const lipX = (y, z) => { let x = 3.6; while (x > 0 && skull(x, y, z) > 0) x -= 0.02; return x; };
/// Резцы и щёчные зубы растут из одной верхней губы.
const FANG = [0.55, 6.75, 11.35];
const CHEEK = [[3.5, 0.42, 0.28], [4.25, 0.62, 0.34], [5.05, 0.5, 0.3], [5.75, 0.38, 0.24]].flatMap(([y, long, r]) => [1, -1].map((m) => {
  const z = LIPS.zc(y) + LIPS.h(m, y), x = max(lipX(y, z + 0.15) - r - 0.06, 0.2), k = m > 0 ? 1 : 0.6;
  return { a: [x * m, y, z + 0.3], b: [x * m, y + 0.03, z - long * k], r };
}));
const incisors = (x, y, z) => {
  const a = abs(x) - FANG[0], h = z - FANG[2], b = y - FANG[1] - 0.1 * h - 0.05 * h * h;
  let d = box(a, b, h, 0.53 - 0.03 * h, 0.27, 1.05, 0.2);
  for (const t of CHEEK) d = min(d, cone(x, y, z, t.a, t.b, t.r, t.r * 0.72));
  return d;
};
const nose = (x, y, z) => {
  const d = melt(egg(x, y, z, 0, 8.75, 13.3, 1.0, 0.84, 0.82), egg(x, y, z, 0, 8.5, 12.7, 0.5, 0.6, 0.5), 0.4);
  return carve(d, egg(abs(x), y, z, 0.5, 9.4, 13.05, 0.25, 0.4, 0.19), 0.08);
};
const eyes = (x, y, z) => hypot(abs(x) - EYE[0], y - EYE[1], z - EYE[2]) - EYE_R;
/// Усы: корень на подушечке между носом и губой.
const pad = (x, z) => { let y = 10; while (skull(x, y, z) > 0) y -= 0.02; return [x, y, z]; };
const ROOTS = [pad(1.0, 13.1), pad(1.25, 12.85), pad(1.1, 12.6)];
const WHISKERS = [
  [ROOTS[0], [3.3, 8.6, 13.5], [6.2, 8.8, 14.6]],
  [ROOTS[1], [3.8, 7.9, 12.95], [6.8, 7.4, 13.3]],
  [ROOTS[2], [3.6, 7.3, 12.4], [6.6, 6.4, 12.3]],
].flatMap((w) => [w, w.map(flip)]);

// ---------------------------------------------------------------- тело: рёбра, руки-палки, мохнатые бёдра

const trunk = (x, y, z) => {
  let d = melt(egg(x, y, z, 0, -0.2, 8.5, 2.15, 1.7, 1.75), egg(x, y, z, 0, 0.3, 6.5, 1.9, 1.75, 1.75), 1.0);
  d = melt(d, egg(x, y, z, 0, 0, 5.35, 1.95, 1.6, 1.15), 0.7);
  return melt(d, egg(x, y, z, 0, -0.1, 9.3, 1.3, 1.2, 0.8), 0.6);
};
const arm = (x, y, z) => melt(cone(x, y, z, SHOULDER, ELBOW, 0.82, 0.66), cone(x, y, z, ELBOW, add(WRIST, F, 0.1), 0.7, 0.62), 0.15);
const leg = (x, y, z) => melt(cone(x, y, z, HIP, KNEE, 1.35, 0.86), cone(x, y, z, KNEE, add(ANKLE, [0, 0, 1], 0.2), 0.84, 0.55), 0.3);
/// Клочья: локти, бока, бёдра, колени, грудь под шеей.
const SHAG = each([
  [[3.6, -0.7, 7.2], [4.2, -1.3, 6.9], [4.5, -2.0, 6.3], 0.5],
  [[4.2, -0.6, 6.5], [4.6, -1.15, 6.0], [4.8, -1.6, 5.3], 0.42],
  [[4.9, -0.3, 5.7], [5.2, -0.75, 5.1], [5.35, -1.0, 4.4], 0.36],
  [[2.3, -0.5, 8.8], [3.1, -1.1, 8.7], [3.8, -1.7, 8.2], 0.55],
  [[1.7, 0.1, 4.7], [2.5, -0.2, 4.4], [3.1, -0.6, 3.7], 0.6],
  [[1.7, -0.6, 4.4], [2.2, -1.3, 3.8], [2.5, -1.8, 3.0], 0.6],
  [[1.0, -1.0, 4.9], [1.4, -1.9, 4.5], [1.6, -2.6, 3.8], 0.55],
  [[2.1, 0.0, 3.2], [2.6, -0.4, 2.7], [2.85, -0.8, 2.1], 0.42],
  [[1.9, -0.1, 2.7], [1.9, -0.8, 2.2], [1.95, -1.3, 1.6], 0.38],
  [[0.5, 1.2, 9.8], [0.7, 1.7, 9.1], [0.7, 1.8, 8.2], 0.5],
]).concat(tuft([0, 1.3, 9.7], [0, 1.9, 8.9], [0, 1.95, 7.8], 0.5));
const body = (x, y, z) => {
  const a = abs(x);
  let d = melt(trunk(x, y, z), arm(a, y, z), 0.5);
  d = melt(d, melt(leg(x, y, z), leg(-x, y, z), 0.3), 0.6);
  return tufts(x, y, z, SHAG, d, 0.3);
};
/// Майка: полотно по туловищу, проймы под мышку, глубокий вырез, лямки.
const neckline = (x, y, z) => hypot(x / (y > 0 ? 1.05 : 0.98), (z - (y > 0 ? 9.9 : 10.1)) / (y > 0 ? 2.35 : 1.5)) - 1;
const armhole = (x, z) => 1 - hypot((abs(x) - 3.15) / 1.62, (z - 9.1) / 2.05);
const hem = (x, y, z) => 4.75 + 0.1 * sin(atan2(x, y) * 3 + 1) - z;
const shirt = (x, y, z) => {
  const t = trunk(x, y, z), turn = atan2(x, y);
  const crease = 0.07 * exp(-(((z - 5.6) / 0.7) ** 2)) * sin(turn * 9 + 2 * sin(turn * 2)) + 0.06 * sin((z * 1.3 - abs(x) * 1.9) * 2.6) * exp(-(((z - 7.0) / 0.9) ** 2));
  const cloth = abs(t - 0.13 - crease) - 0.1;
  return max(cloth, -neckline(x, y, z) * 0.95, armhole(x, z) * 1.5, hem(x, y, z), z - 11) ;
};

// ---------------------------------------------------------------- хвост: голый, в кольцах

const NAKED = nakedTail(TAIL, 0.74, 0.13);

// ---------------------------------------------------------------- привязка к костям

const bodyW = bodyBones({ trunk, arm, shoulder: SHOULDER, elbow: ELBOW, wrist: WRIST, hip: HIP, knee: KNEE, ankle: ANKLE });
const shirtW = (p) => chain(p, ['hips', 'spine', 'chest'], [[0, 0, 5.9], [0, 0, 7.5]], [[0, 0, 1], [0, 0, 1]], [0.8, 0.9]);
const HAIR = CREST.concat(CHEEKS, NAPE);
const headW = (p) => {
  const e = DISH.bones(p), n = step(11.2, 9.7, p[2]) * step(2.6, 1.8, hypot(p[0], p[1] - 0.4));
  return [['ear' + side(p), e], ['neck', n * (1 - e)], ['head', (1 - n) * (1 - e)]];
};
const headFlow = (p) => DISH.flow(p) ?? comb(p, HAIR.concat(EAR_IN), norm(sub(p, [0, 10.5, 12.8])), 0.35);
const bodyFlow = (p) => {
  const q = [abs(p[0]), p[1], p[2]], s = Math.sign(p[0]) || 1;
  let v = [0, -0.25, -1];
  if (arm(...q) < trunk(...q)) { const d = along(q, [SHOULDER, ELBOW, WRIST])[3]; v = [d[0] * s, d[1], d[2]]; }
  return comb(p, SHAG, v, 0.3);
};

// ---------------------------------------------------------------- части

const M = { FUR: 0, BODY: 1, HAND: 2, FOOT: 3, TAIL: 4, NOSE: 5, SHIRT: 6, BITE: 7 };
const earAux = (p) => [0, DISH.isEar(p) ? 0 : tipOf(p, HAIR)];
const CLAWS = HAND.claws(0.55, 0.11).concat(FEET.claws(0.6, 0.12));
const parts = [
  { name: 'голова', mat: M.FUR, head: true, sdf: headIn, lo: [-9, -5.6, 7.6], hi: [9, 9.4, 23], cell: 0.16, bones: headW, flow: headFlow, aux: earAux },
  { name: 'нос', mat: M.NOSE, head: true, sdf: nose, lo: [-1.3, 7.4, 11.8], hi: [1.3, 9.9, 14.5], cell: 0.09, bones: only('head') },
  { name: 'глаза', mat: MAT.EYE, head: true, sdf: eyes, lo: [-3.6, 1.1, 12.8], hi: [3.6, 4.8, 16.5], cell: 0.24, bones: only('head') },
  { name: 'резцы', mat: M.BITE, head: true, sdf: incisors, lo: [-3.3, 3, 9.9], hi: [3.3, 8, 13.4], cell: 0.09, bones: only('head') },
  { name: 'усы', mat: MAT.WHISKER, head: true, thin: true, tiny: true, mesh: () => hairs(WHISKERS, 0.06), bones: only('head') },
  { name: 'тело', mat: M.BODY, sdf: body, lo: [-6.6, -3.4, 0.7], hi: [6.6, 3, 11.8], cell: 0.15, bones: bodyW, flow: bodyFlow, aux: (p) => [tipOf(p, SHAG), 0] },
  { name: 'майка', mat: M.SHIRT, sdf: shirt, lo: [-2.8, -2.6, 4.2], hi: [2.8, 2.9, 10.9], cell: 0.11, bones: shirtW, aux: (p) => [max(-neckline(...p) * 0.95, armhole(p[0], p[2]) * 1.5, hem(...p)), 0] },
  { name: 'кисть', mat: M.HAND, sdf: HAND.sdf, lo: [4.4, -2.0, 1.3], hi: [8.8, 2.6, 5.8], cell: 0.12, bones: HAND.bones, twin: true, flow: () => F, aux: HAND.local },
  { name: 'ступня', mat: M.FOOT, sdf: FEET.sdf, lo: [0.4, -2, -0.3], hi: [3.7, 4.2, 2.6], cell: 0.13, bones: FEET.bones, twin: true, flow: () => [0, 1, 0] },
  { name: 'когти', mat: MAT.CLAW, tiny: true, sdf: (x, y, z) => tufts(x, y, z, CLAWS, 1e9, 0.01), lo: [0.7, -1.6, 0], hi: [9.0, 4.4, 4.2], cell: 0.08, bones: (p) => (p[2] < 1 && p[1] > 1.8 && p[0] < 3.6 ? [['toeR', 1]] : HAND.bones(p)), twin: true },
  { name: 'хвост', mat: M.TAIL, sdf: NAKED.sdf, lo: [-1, -10.4, 1.7], hi: [1, 0, 14], cell: 0.13, bones: NAKED.bones, flow: NAKED.flow, aux: (p) => [NAKED.at(p), 0] },
  ...PISTOL,
];

// ---------------------------------------------------------------- краска

/// Голая розовая кожа: мягкие тени, румянец на косточках, морщинки. Общая для Сёмы, Дохлика и Очкарика.
export const SKIN = `
/// Сколько света просвечивает: в тени кожа остаётся тёплой.
void warmth(float k){float s=min(ss(-.15,.35,dot(n,uKey)),mix(1.,shade(vSun),uSelf));c+=c*vec3(1.05,.38,.12)*(1.-s)*k;}
void bare(vec3 base,vec3 deep){c=mix(deep,base,ss(.05,.62,noise(q*1.3)*.7+n2*.15+.16));c*=.96+.08*n2;soft=.14;fold=vec2(.12,.3);ridge=1.1;rimK=.8;warmth(.55);}
/// Лапа по своим осям: косточки темнее, ладонь светлее, складки поперёк суставов.
void palmy(vec3 base,vec3 deep,vec3 pale,float k){bare(base,deep);vec2 a=aux/k;
 c=mix(c,pale,cut(a.y-.42+.15*(n1-.5))*ss(.1,.4,a.x)*.8);c=mix(c,deep,ss(1.4,1.8,a.x)*ss(2.25,1.9,a.x)*.45+ss(2.9,3.6,a.x)*.5);
 ink=max(ink,(line(a.x-2.72+.25*(n1-.5),.035)+line(a.x-2.5+.25*(n1-.5),.028))*step(a.y,.25)*.55*ss(.35,.6,n1));}
/// Голый хвост: кольца чешуи, aux.x — место вдоль.
void ringy(vec3 base,vec3 deep){bare(base,deep);float r=fract(aux.x*3.4)-.5;c*=.88+.2*ss(-.5,.35,r);ink=max(ink,line(abs(r)-.5,.05+.02*n1)*.75*ss(.25,.6,noise(vec3(aux.x*3.,q.x*2.,1.))+.35));}
`;
const glsl = {
  common: DISH.glsl + `
const vec3 EYE=${v3(EYE)};
/// Рот: меньше нуля — внутри.
float mouth(vec3 p){float zc=11.72+1.15*(1.-smoothstep(2.3,5.4,p.y)),w=.5*mix(.55,1.,smoothstep(-.6,.6,p.x))*pow(clamp((p.y-2.45)/1.9,0.,1.),.6);return max(abs(p.z-zc)-w,2.45-p.y);}
float slit(vec3 p){float x=abs(p.x)-EYE.x,z=p.z-EYE.z;return max(max(z-.34-.46*x,-z-.98+.08*x),max(x-1.54+.24*(z-.4)*(z-.4),-x-1.36+.3*(z+.35)*(z+.35)));}
`,
  furry: [0, 1],
  pen: `float pen(vec3 r,int m,float w){if(m==2||m==3)w*=.85;if(m==7)w*=.75;if(m==4)w*=.8;
 if(m==0){w*=ss(1.7,2.3,length(vec3(abs(r.x),r.yz)-EYE));if(r.y>2.4&&r.z<13.6)w*=ss(-.02,.3,mouth(r));if(r.y>2.&&r.z>14.4&&r.z<17.2)w*=ss(.5,1.1,abs(r.x));}
 return w;}`,
  paint: SKIN + `

void head(){coat(12.,5.);vec3 p=q;float x=abs(p.x),e=(h-.5)*.5;
 c=mix(C(0xa99b93),C(0x857872),ss(14.6,17.6,p.z+e));c=mix(c,C(0x8a7d77),ss(1.2,-1.6,p.y+e));
 // светлые щёки и испод морды
 c=mix(c,C(0xc3b5a8),ss(13.2,12.2,p.z+e*1.4-.12*p.y+.6)*ss(1.,2.6,p.y));
 c=mix(c,C(0xb3a59b),ss(5.2,7.2,p.y+e)*.7);
 // ухо: снаружи шерсть, в чаше голая кожа с прожилками
 vec4 e4=dish(p);if(e4.w>.5){float in_=cut(e4.x-.085+.012*(n1-.5))*step(0.,e4.z);
  vec3 pink=C(0xee9f90);float vein=line(sin(e4.y*5.+2.2*noise(q*.9)),.07)*ss(.12,.4,e4.x);pink=mix(pink,C(0xcf716a),vein*.4);pink=mix(pink,C(0xc9645f),ss(-1.6,-3.2,q.z-19.6+.6*(n1-.5))*.75);
  c=mix(c,pink,in_);if(in_>.5){fur=false;h=.5;soft=.02;warmth(1.15);}ink=max(ink,line(e4.x-.085+.012*(n1-.5),.012)*step(0.,e4.z)*.85);}
 // рот: жирная губа от щеки до резцов, внутри темно; складка ухмылки уходит на щёку
 float m=mouth(p);if(p.y>2.2&&p.z<13.6&&p.z>10.2){if(m<.05){fur=false;h=.5;c=mix(C(0x5a2226),C(0x210d11),ss(-.03,-.35,m));soft=.3;foldK=.3;}ink=max(ink,line(m-.06,.07));}
 ink=max(ink,line(p.z-12.87-.75*(2.5-p.y),.075)*step(1.55,p.y)*step(p.y,2.56)*step(1.5,x));
 float near=length(vec3(x,p.yz)-EYE);
 vec3 roots[3]=vec3[3](${ROOTS.map(v3)});for(int i=0;i<3;i++)ink=max(ink,1.-ss(.07,.11,length(vec3(x,p.yz)-roots[i])));
 // тёмная глазница, чистая кромка разреза
 float s=slit(p),front=ss(EYE.y-.2,EYE.y+.5,p.y);c=mix(c,C(0x554a49),ss(.75,.1,s+e*.6)*front*.8*ss(3.1,2.2,near));
 // верхнее веко — жирный мазок брови, к носу толще
 float top=p.z-EYE.z-.34-.46*(x-EYE.x),ex=x-EYE.x;
 if(p.y>EYE.y)ink=max(ink,max((1.-ss(.08,.13,s))*ss(2.75,2.55,near),ss(2.75,2.55,near)*(1.-cut(top-.42+.14*ex+.12*(h-.5)))*cut(top)*step(-1.75,ex)*step(ex,1.75)));
 if(e4.w<.5){float tip=aux.y+(h-.5)*.3;c*=mix(.72,1.,ss(.02,.35,tip+step(aux.y,.001)));c=mix(c,C(0xd2c3b4),ss(.45,.85,tip)*.75);}
 if(fur)strands();rimK=ss(1.9,2.6,near)*(fur?1.:.3)*mix(1.,.2,ss(2.5,4.5,p.y));rimT=.1;fold=vec2(.2,.46);foldH=0.;}
bool paint(){
 if(mat==0)head();
 else if(mat==1){coat(12.,5.);float e=(h-.5)*.6;c=mix(C(0xa3958e),C(0x857872),ss(.6,-1.2,q.y+e));float tip=aux.x+(h-.5)*.3;c*=mix(.74,1.,ss(.02,.35,tip+step(aux.x,.001)));c=mix(c,C(0xcfc0b1),ss(.45,.85,tip)*.7);c=mix(c,C(0xb9aba0),ss(.8,1.8,q.y+e)*step(4.6,q.z)*.8);strands();rimT=.1;fold=vec2(.2,.46);foldH=0.;}
 else if(mat==2)palmy(C(0xe59184),C(0xb9605a),C(0xf2b3a4),.92);
 else if(mat==3){bare(C(0xe59184),C(0xbd655f));ink=max(ink,line(fract(q.y*1.1+.2*n1)-.5,.03)*ss(1.4,1.8,q.y)*ss(3.,2.4,q.y)*step(.5,q.z)*.5);c=mix(c,C(0x9c5350),ss(.14,.05,q.z));}
 else if(mat==4)ringy(C(0xe28c80),C(0xb65f5a));
 else if(mat==5){bare(C(0xef8f86),C(0xd2645f));gloss=.9;}
 else if(mat==6){c=C(0xf0b42a)*(.88+.22*n1)*(.95+.1*n2);float s=dot(q,vec3(5.,0.,0.));c*=1.-.07*line(fract(atan(q.x,q.y)*7.)-.5,.12);
  // кант по вырезу, проймам и подолу
  float e=-aux.x;c=mix(c,C(0xffd56a),ss(.17,.15,e));ink=max(ink,line(e-.17,.018)*.8);c=mix(c,C(0xd99320),ss(5.6,4.9,q.z)*.35);ridge=1.4;rimK=.55;fold=vec2(.14,.4);foldK=.7;}
 else if(mat==7){c=C(0xfff3d6)*mix(.93,1.,n1);c=mix(c,C(0xe2bd7c),ss(11.5,12.2,q.z)*mix(.45,.8,ss(5.9,6.2,q.y)));gloss=.5;soft=.1;foldK=.4;}
 else if(mat==20){ink=ss(-.09,-.05,slit(q));eye(EYE,.24+.42*(abs(q.x)-EYE.x),-.98,.42,.2,C(0xf6ee9a),C(0xc9b32e),C(0x6b5f5c));}
 else return false;
 return true;}`,
};

export default {
  key: 'krysa', name: 'Сёма', alt: 'Крыса Сёма', rig, parts, glsl,
  page: {
    face: 14.4, mid: 9, pace: { walk: { cycle: 0.86, reach: 3.7, stance: 0.6 }, run: { cycle: 0.42, reach: 4.4, stance: 0.34 }, sneak: { cycle: 1.1, reach: 3.2, stance: 0.62 } },
    moves: {
      // кулаки по бокам, грудь колесом: майку видно. Раз в девять секунд потирает лапки — замышляет
      idle(t) {
        const p = idle(t), b = sin(t * 2.3), a = { ...p, sp: p.sp - 0.08, hp: p.hp - 0.05, gp: 0.1 + b * 0.02, gr: p.gr + sin(t * 0.9) * 0.05,
          ARx: 2.15, ARy: 1.5, ARz: -3.1 + b * 0.08, ALx: 2.0, ALy: 2.3, ALz: -2.6 + b * 0.08, cR: 0.95, cL: 0.95 };
        const rub = step(0.8, 0.95, sin(t * 0.7 - 2.6)), s = sin(t * 8.5), c = cos(t * 8.5) * 0.5;
        return rub ? blend(a, { ...a, sp: p.sp - 0.12, ARx: -1.42, ARy: 3.3 + s * 0.42, ARz: -1.75 + c * 0.3, ALx: -1.42, ALy: 3.3 - s * 0.42, ALz: -1.6 - c * 0.3, pRx: 1, pLx: 1, pRy: -0.3, pLy: -0.3, pRz: -0.7, pLz: -0.7,
          uR: 1, uL: 1, fRx: -0.25, fLx: -0.25, fRy: 0.75, fLy: 0.75, fRz: 0.6, fLz: 0.6, nRx: -1, nLx: -1, nRy: -0.1, nLy: -0.1, nRz: 0.1, nLz: 0.1, cR: 0.32 + s * 0.12, cL: 0.32 - s * 0.12 }, rub) : a;
      },
      walk(ph) { const p = walk(ph); return { ...p, hz: p.hz - 0.35, sp: p.sp - 0.12, hp: p.hp - 0.08, ARx: p.ARx + 0.7, ALx: p.ALx + 0.7, ARz: p.ARz + 0.5, ALz: p.ALz + 0.5, cR: 0.7, cL: 0.7 }; },
      // семенит, стелется по земле, хвост струной
      run(ph) { const p = run(ph); return { ...p, hz: p.hz - 0.7, hp: p.hp - 0.16, gp: p.gp + 0.04, ARx: p.ARx + 0.4, ALx: p.ALx + 0.4, tu: 0.7, tp: 0.05 }; },
    },
    own(q, p, gun) { const w = p.uR > 0.5 ? 0 : 0.55; return { ...q, gy: q.gy + 1.6, gx: q.gx + 0.25, ARx: q.ARx + w, ALx: q.ALx + w, ARy: q.ARy + w, ALy: q.ALy + w }; },
    tune(p) { return { ...p, lid: max(p.lid, 0.2), sp: p.sp - 0.06 }; },
  },
};
