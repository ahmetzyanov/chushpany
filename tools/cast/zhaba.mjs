// Зина — жаба из подвальной лужи: голова вросла в плечи, рот углами вниз, веки тяжёлые. Не ходит, а шлёпает прыжками.
import { min, max, abs, hypot, sin, cos, atan2, PI, clamp, mix, step, add, sub, dot, cross, norm, melt, carve, egg, cone, tuft, flip, side, bend, chain, skeleton, paws, PISTOL, MAT } from './kit.mjs';

// ---------------------------------------------------------------- суставы

const HEAD = [0, 0.3, 9.7];
const SHOULDER = [4.2, -0.3, 8.5], ELBOW = [6.9, -1.0, 6.1], WRIST = [8.2, 0.5, 3.7];
const HIP = [2.5, -0.3, 4.4], KNEE = [4.6, 0.9, 3.0], ANKLE = [4.3, -0.4, 0.95], BALL = [4.3, 1.3, 0.35];
/// Пальцы толстые, на концах круглые подушечки.
const HAND = paws({
  elbow: ELBOW, wrist: WRIST, palm: [-0.8, 0.2, -0.5], size: 1.18, wide: 1.06, fingers: [
    ['idx', [[1.6, 0.0, 0.86], [2.5, 0.12, 1.06], [3.15, 0.34, 1.14]], [0.5, 0.42, 0.54]],
    ['mid', [[1.75, 0.0, 0.0], [2.75, 0.12, 0.0], [3.5, 0.36, 0.0]], [0.52, 0.44, 0.57]],
    ['pin', [[1.55, 0.0, -0.84], [2.35, 0.12, -1.06], [2.95, 0.34, -1.16]], [0.48, 0.41, 0.52]],
    ['thu', [[0.5, 0.3, 0.85], [1.15, 0.6, 1.62], [1.75, 0.76, 2.0]], [0.6, 0.5, 0.58]],
  ],
});
const { F } = HAND;
const THROAT = [0, 4.0, 9.2];
const rig = skeleton({
  at: { hips: [0, -0.2, 4.6], spine: [0, -0.3, 5.8], chest: [0, -0.4, 7.2], neck: [0, -0.2, 8.8], head: HEAD, ear: [3, 1, 14], shoulder: SHOULDER, elbow: ELBOW, wrist: WRIST, hip: HIP, knee: KNEE, ankle: ANKLE, ball: BALL },
  hand: HAND, extra: [{ name: 'throat', parent: 'head', at: THROAT }], heel: [4.3, -1.5, 0],
});

// ---------------------------------------------------------------- туловище

const hit = (o, d, f) => { d = norm(d); let t = 13; while (t > 0 && f(...add(o, d, t)) > 0.01) t -= max(f(...add(o, d, t)) * 0.6, 0.02); return add(o, d, t); };
const trunk = (x, y, z) => {
  const a = abs(x);
  let d = egg(x, y, z, 0, 0.7, 5.9, 4.25, 3.9, 3.7);
  d = melt(d, egg(x, y, z, 0, -1.5, 8.6, 4.7, 3.9, 4.0), 1.6);
  d = melt(d, egg(a, y, z, 3.5, -0.4, 8.7, 2.1, 2.0, 1.9), 1.0);
  // складка внизу пуза
  return d;
};
const arm = (a, y, z) => {
  let d = cone(a, y, z, SHOULDER, ELBOW, 1.75, 1.25);
  d = melt(d, egg(a, y, z, 5.7, -0.35, 7.5, 1.5, 1.45, 1.45), 0.5);
  d = melt(d, cone(a, y, z, ELBOW, add(WRIST, F, -0.5), 1.35, 1.05), 0.45);
  d = melt(d, egg(a, y, z, 7.45, -0.45, 5.3, 1.45, 1.5, 1.45), 0.5);
  return melt(d, cone(a, y, z, add(WRIST, F, -0.6), add(WRIST, F, 0.5), 0.98, 0.85), 0.3);
};
/// Бедро и голень — два замкнутых куска с общим шаром в колене: нога толстая и короткая, цельная кожа на сгибе вывернулась бы.
const upper = (a, y, z) => cone(a, y, z, [2.4, 0.1, 4.7], KNEE, 1.7, 1.4);
const lower = (a, y, z) => melt(cone(a, y, z, KNEE, [ANKLE[0], ANKLE[1], 1.0], 1.36, 0.8), egg(a, y, z, 4.55, -0.1, 2.3, 1.05, 1.15, 1.1), 0.4);
const leg = (a, y, z) => melt(upper(a, y, z), lower(a, y, z), 0.5);
const limbs = (a, y, z) => min(arm(a, y, z), leg(a, y, z));
const body0 = (x, y, z) => { const a = abs(x); return melt(melt(trunk(x, y, z), arm(a, y, z), 0.7), leg(a, y, z), 0.6); };

// ---------------------------------------------------------------- голова

const EYE = [3.0, 3.0, 13.55], EYE_R = 1.95;
/// Рот по углу вокруг морды: посередине высоко, к углам вниз.
const LIPS = { y: 2.3, rx: 4.75, ry: 4.55, end: 1.36 };
const round = (x, y) => atan2(x, max(y - LIPS.y, 0.02));
const mouth = (a) => { const t = abs(a) / LIPS.end; return 11.55 - 1.15 * t * t - 0.95 * t ** 6; };
const rim = (x, y) => (hypot(x / LIPS.rx, (y - LIPS.y) / LIPS.ry) - 1) * 4.6;
const slit = (a, y, z) => {
  const ex = a - EYE[0], ez = z - EYE[2];
  return max(ez - 0.3 - 0.46 * ex, -ez - 1.02 - 0.03 * ex, abs(ex) - 1.74 + 0.16 * (ez + 0.2) ** 2, hypot(ex, y - EYE[1], ez) - EYE_R - 0.34, EYE[1] - y);
};
const face0 = (x, y, z) => {
  const a = abs(x), t = round(a, y);
  let d = egg(x, y, z, 0, 1.0, 11.7, 4.9, 4.4, 3.0);
  d = melt(d, egg(x, y, z, 0, 3.7, 11.75, 4.35, 3.35, 1.75), 1.0);
  // горло и подбородок
  d = melt(d, egg(x, y, z, 0, 3.45, 9.45, 4.75, 3.95, 2.35), 0.9);
  // губы: верхняя нависает, нижняя выпячена
  if (t < 1.62) {
    const m = mouth(t), r = rim(a, y), end = max(t - LIPS.end, 0) * 3;
    d = melt(d, hypot(r + 0.18, z - m - 0.46, end) - 0.46, 0.5);
    d = melt(d, hypot(r + 0.12, z - m + 0.6, end) - 0.56, 0.5);
    d = carve(d, hypot(r - 0.62, z - m + 1.42, max(t - 1.1, 0) * 5) - 0.2, 0.5);
    d = carve(d, hypot((r - 0.05) * 0.8, z - m, max(t - LIPS.end - 0.04, 0) * 4) - 0.15, 0.22);
  }
  // бугры глаз, веко, бровь
  d = melt(d, hypot(a - EYE[0], y - EYE[1] + 0.25, z - EYE[2] - 0.05) - EYE_R - 0.3, 0.7);
  d = melt(d, egg(a, y, z, EYE[0] + 0.1, 1.9, 14.05, 1.9, 2.2, 1.55), 0.7);
  d = melt(d, cone(a, y, z, [0.55, 5.2, 13.2], [4.7, 3.35, 15.0], 0.66, 0.5), 0.4);
  // морщины между бровями
  d = carve(d, cone(a, y, z, [0.42, 4.9, 14.05], [0.7, 3.7, 14.9], 0.1, 0.06), 0.2);
  d = melt(d, cone(a, y, z, [1.7, 4.95, 12.35], [4.7, 3.5, 12.6], 0.42, 0.35), 0.45);
  // нос: два бугорка с дырочками
  d = melt(d, egg(a, y, z, 0.8, 6.0, 12.95, 0.6, 0.7, 0.5), 0.45);
  d = carve(d, egg(a, y, z, 0.85, 6.72, 13.05, 0.17, 0.3, 0.24), 0.12);
  return d;
};
const eyes = (x, y, z) => hypot(abs(x) - EYE[0], y - EYE[1], z - EYE[2]) - EYE_R;
const whole0 = (x, y, z) => melt(face0(x, y, z), body0(x, y, z), 1.5);

// ---------------------------------------------------------------- бородавки и пятна

const rnd = (i) => { const s = sin(i * 127.1 + 11.7) * 43758.5453; return s - Math.floor(s); };
const zone = (p) => atan2(abs(p[0]), p[1] + 0.6);
const armK = (q) => step(-0.9, 0.9, trunk(...q) - arm(...q)) * step(-1.3, 1.0, dot(sub(q, SHOULDER), norm(sub(ELBOW, SHOULDER))));
/// Место, радиус бугра, радиус пятна. На пузе, горле и у глаз их нет.
const WARTS = [];
for (let i = 0; WARTS.length < 92 && i < 4000; i++) {
  const u = rnd(i) * PI, v = rnd(i + 0.5) * 1.75 - 0.75, limb = rnd(i + 0.25) < 0.34;
  let o = [0, -0.6, 8.6], d = [sin(u), cos(u), v];
  if (limb) { const [a, b] = [[SHOULDER, ELBOW], [ELBOW, WRIST], [HIP, KNEE], [KNEE, ANKLE]][Math.floor(rnd(i + 0.7) * 4)]; o = add(a, sub(b, a), 0.12 + 0.56 * rnd(i + 0.9)); d = [cos(u * 2) * 0.8 + 0.5, sin(u * 2) - 0.25, v]; }
  const p = limb ? add(o, norm(d), 0) : hit(o, d, whole0);
  const q = limb ? (() => { let t = 0; while (body0(...add(o, norm(d), t)) < 0 && t < 5) t += 0.03; return add(o, norm(d), t); })() : p;
  const r = (0.22 + 0.42 * rnd(i + 0.33) ** 1.6) * (limb ? 0.75 : q[1] < -1 ? 1.25 : 0.85);
  // у запястья и щиколотки кожу продолжает другая часть: пятно там оборвалось бы
  if (hypot(...sub(q, WRIST)) < 3.3 || hypot(...sub(q, ANKLE)) < 1.7) continue;
  if (abs(armK(q) - 0.5) < 0.36) continue; // под мышкой кожа тянется
  if (q[2] < 1.5 || q[0] < 0.1 || (zone(q) < 1.25 && (q[2] < 12.6 || limb))) continue;
  if (hypot(q[0] - EYE[0], q[1] - EYE[1], q[2] - EYE[2]) < EYE_R + 0.55 + r || (q[1] > 2.4 && !limb)) continue;
  if (round(q[0], q[1]) < 1.55 && q[2] < 12.4 && !limb) continue;
  if (abs(leg(...q) - min(trunk(...q), arm(...q))) < r + 0.7 || (leg(...q) < trunk(...q) && abs(upper(...q) - lower(...q)) < r + 0.3)) continue; // в паху и на сгибе колена кожа ходит
  if (WARTS.some((w) => hypot(...sub(w.p, q)) < (w.r + r) * 1.5 + 0.12)) continue;
  WARTS.push({ p: q, r, spot: rnd(i + 0.6) < 0.62 ? r * (1.15 + 0.35 * rnd(i + 0.8)) : 0 });
}
const warts = (x, y, z, d, list = WARTS) => {
  if (d > 1.2) return d;
  x = abs(x);
  for (const { p, r } of list) { const e = hypot(x - p[0], y - p[1], z - p[2]) - r * 0.92; if (e < d + 0.3) d = melt(d, e, 0.28); }
  return d;
};
const spot = (p, list = WARTS) => { const a = abs(p[0]); let d = 2; for (const w of list) if (w.spot) d = min(d, hypot(a - w.p[0], p[1] - w.p[1], p[2] - w.p[2]) - w.spot); return d; };

/// Ноги — отдельные части, шаром внутри пуза: в рывке бедро уходит назад и кожа не рвётся. Бородавки — каждой своей.
const onLeg = ({ p }) => leg(...p) < min(trunk(...p), arm(...p)), isUp = ({ p }) => upper(...p) < lower(...p);
const TOPWARTS = WARTS.filter((w) => !onLeg(w)), UPWARTS = WARTS.filter((w) => onLeg(w) && isUp(w)), LOWWARTS = WARTS.filter((w) => onLeg(w) && !isUp(w));
const body = (x, y, z) => warts(x, y, z, melt(trunk(x, y, z), arm(abs(x), y, z), 0.7), TOPWARTS);
/// Голова переходит в тело плавно и уходит под его кожу: шва не видно, а от первого лица её можно не рисовать.
const head = (x, y, z) => {
  const b = body0(x, y, z) + 0.16;
  let d = melt(face0(x, y, z), b, 1.5);
  d = warts(x, y, z, d);
  const a = abs(x);
  d = carve(d, slit(a, y, z), 0.12);
  return max(d, 7.6 - z - 0.15 * y);
};

// ---------------------------------------------------------------- лапы

const TOES = [[-1.75, 2.35], [-0.68, 3.2], [0.62, 3.3], [1.8, 2.5]];
const foot = (x, y, z) => {
  const u = x - ANKLE[0], w = 0.2;
  let d = melt(egg(u, y, z, 0, -0.5, 0.62, 0.86, 1.05, 0.66), cone(u, y, z, [0, -0.35, 1.9], [0, -0.3, 0.8], 0.78, 0.8), 0.5);
  d = melt(d, egg(u, y, z, 0, 0.55, 0.5, 1.0, 1.2, 0.52), 0.4);
  // перепонка: веер между пальцами, край вогнут
  const r = hypot(u, y + 0.5), t = atan2(u, y + 0.5), g = (t + 0.62) / 0.4, edge = 2.95 + 0.55 * abs(sin(PI * clamp(g, 0, 3))) * -1 - max(abs(t) - 0.62, 0) * 9;
  d = melt(d, max(hypot(max(r - edge, 0), max(abs(z - 0.26) - 0.1, 0)) - 0.08, -y - 0.2), 0.25);
  let e = 1e9;
  for (const [a, b] of TOES) e = min(e, cone(u, y, z, [a * 0.25, 0.4, 0.5], [a * 0.92, b * 0.92, 0.32], 0.45, 0.27), egg(u, y, z, a, b, 0.34, 0.47, 0.52, 0.34));
  d = melt(d, e, 0.2);
  return -melt(-d, z, w);
};
const footW = (p) => { const a = step(1.8, 0.9, p[2]), t = step(-0.35, 0.6, p[1] - BALL[1]); return [['shinR', 1 - a], ['footR', a * (1 - t)], ['toeR', a * t]]; };
/// Кисть: между пальцами — короткая перепонка.
const hand = (x, y, z) => {
  const [f, n, s] = HAND.local([x, y, z]).map((c) => c / HAND.size), d = HAND.sdf(x, y, z);
  return melt(d, (hypot(max(f - 2.35 + 0.35 * cos(s * 6.2), 0), max(abs(n - 0.05) - 0.12, 0), max(abs(s) - 0.95, 0)) - 0.06) * HAND.size, 0.2);
};

// ---------------------------------------------------------------- тина: нитки и листочки ряски

/// Точка над кожей (вместе с бородавками) и нормаль в ней.
const skinAll = (x, y, z) => warts(x, y, z, whole0(x, y, z));
const stick = ([x, y, z], up = 0.1) => {
  const c = [0, -0.4, 9.5], n = norm(sub([x, y, z], c)), e = 0.2;
  let t = 12; while (t > 0 && skinAll(...add(c, n, t)) > up) t -= 0.03;
  const p = add(c, n, t), f = (i) => { const q = [...p], r = [...p]; q[i] += e; r[i] -= e; return whole0(...q) - whole0(...r); };
  return [p, norm([f(0), f(1), f(2)])];
};
const WEED = [
  [[2.6, 1.6, 17], [3.9, -0.2, 14.9], [5.9, -0.9, 11.4]], [[1.4, 0.2, 16], [3.6, -2.6, 14.4], [4.9, -3.8, 9.6]],
  [[0.9, -0.4, 16], [0.8, -3.6, 13.6], [1.5, -5.2, 9.8]], [[-2.2, -0.8, 16], [-3.4, -3.0, 13], [-3.4, -4.6, 9.0]],
].map((w, k) => { const at = tuft(...w, 0).at; return Array.from({ length: 12 }, (_, i) => add(stick(add(at(i / 11), [0.3 * sin(i * 1.3 + k * 2), 0, 0]))[0], [0, 0, 0])); });
const PADS = WEED.flatMap((w, k) => [1, 4, 7, 10].map((i) => [...stick(add(w[i], [i % 2 ? 0.35 : -0.35, 0, 0.1]), 0.16), 0.26 + 0.2 * rnd(i + k * 3.1)]));
const duckweed = (x, y, z) => {
  let d = 1e9;
  for (const w of WEED) for (let i = 0; i < 11; i++) d = min(d, cone(x, y, z, w[i], w[i + 1], 0.13 - i * 0.004, 0.126 - i * 0.004));
  for (const [p, n, r] of PADS) { const q = sub([x, y, z], p), h = dot(q, n), w = hypot(...add(q, n, -h)); d = min(d, hypot(max(w - r, 0), h + w * w * 0.1) - 0.1); }
  return d;
};
/// Листочек (1) или нитка (0) — краске.
const leaf = (p) => [PADS.some(([c, , r]) => hypot(...sub(p, c)) < r + 0.14) ? 1 : 0, 0];

// ---------------------------------------------------------------- привязка к костям

/// Насколько место — рука (или нога), а не туловище.
const nape = (p) => step(8.7, 11.0, p[2] + 0.42 * p[1]);
const bodyW = (p) => {
  const q = [abs(p[0]), p[1], p[2]], s = side(p), k = armK(q), t = 1 - k, h = nape(p) * t;
  const spine = chain(p, ['hips', 'spine', 'chest'], [[0, 0, 5.0], [0, 0, 7.0]], [[0, 0, 1], [0, 0, 1]], [1.1, 1.2]).map(([n, w]) => [n, w * (t - h)]);
  const sac = (h > 0 ? step(3.4, 0.6, hypot(p[0] * 0.75, (p[1] - 6.2) * 0.8, p[2] - 9.2)) : 0) * h;
  return spine.concat([['head', h - sac], ['throat', sac]],
    chain(q, ['arm' + s, 'fore' + s, 'hand' + s], [ELBOW, add(WRIST, F, 0.1)], [bend(SHOULDER, ELBOW, WRIST), F], [0.85, 0.4]).map(([n, w]) => [n, w * k]));
};

const shinW = (p) => chain(p, ['shinR', 'footR'], [[ANKLE[0], ANKLE[1], 1.2]], [[0, 0, -1]], [0.5]);

// ---------------------------------------------------------------- части

const M = { BODY: 0, HEAD: 1, PAW: 2, FOOT: 3, WEED: 4 };
/// Краске: до пятна (меньше нуля — внутри) и насколько это рука или нога.
const skinAux = (p) => { const q = [abs(p[0]), p[1], p[2]]; return [spot(p, TOPWARTS), armK(q)]; };
const PARTS = [
  { name: 'тело', mat: M.BODY, sdf: body, lo: [-9.8, -6.2, 0.6], hi: [9.8, 5.4, 13.4], cell: 0.2, bones: bodyW, aux: skinAux },
  { name: 'бедро', mat: M.BODY, sdf: (x, y, z) => warts(x, y, z, upper(x, y, z), UPWARTS), lo: [0.2, -2.6, 0.9], hi: [6.8, 3.2, 7.0], cell: 0.18, bones: () => [['thighR', 1]], twin: true, aux: (p) => [spot(p, UPWARTS), 1.5] },
  { name: 'голень', mat: M.BODY, sdf: (x, y, z) => warts(x, y, z, lower(x, y, z), LOWWARTS), lo: [2.6, -2.2, 0.6], hi: [6.8, 3.2, 5.2], cell: 0.16, bones: shinW, twin: true, aux: (p) => [spot(p, LOWWARTS), 1] },
  { name: 'голова', mat: M.HEAD, head: true, sdf: head, lo: [-6.4, -5.8, 6.6], hi: [6.4, 8.0, 17.2], cell: 0.165, bones: bodyW, aux: skinAux },
  { name: 'глаза', mat: MAT.EYE, head: true, sdf: eyes, lo: [-5.2, 0.9, 11.3], hi: [5.2, 5.2, 15.8], cell: 0.26, bones: () => [['head', 1]] },
  { name: 'кисть', mat: M.PAW, sdf: hand, lo: [5.6, -2.6, -1.6], hi: [11.4, 5.2, 5.4], cell: 0.15, bones: HAND.bones, twin: true, aux: HAND.local },
  { name: 'ступня', mat: M.FOOT, sdf: foot, lo: [1.6, -2, -0.3], hi: [7.1, 4.3, 2.9], cell: 0.14, bones: footW, twin: true },
  { name: 'тина', mat: M.WEED, head: true, tiny: true, sdf: duckweed, lo: [-7, -7, 7], hi: [8, 4, 17], cell: 0.12, bones: bodyW, aux: leaf },
  ...PISTOL,
];

// ---------------------------------------------------------------- краска

const v3 = (p) => `vec3(${p.map((c) => c.toFixed(3))})`, n3 = (c) => c.toFixed(3);
const glsl = {
  common: `
const vec3 EYE=${v3(EYE)};
float around(vec3 p){return atan(abs(p.x),max(p.y-${n3(LIPS.y)},.02));}
float mouth(float a){float t=a/${n3(LIPS.end)};return 11.55-1.15*t*t-.95*pow(t,6.);}
float slit(vec3 p){float ex=abs(p.x)-EYE.x,ez=p.z-EYE.z;return max(max(ez-.3-.46*ex,-ez-1.02-.03*ex),max(max(abs(ex)-1.74+.16*(ez+.2)*(ez+.2),length(vec3(ex,p.y-EYE.y,ez))-2.29),EYE.y-p.y));}
`,
  furry: [],
  pen: `float pen(vec3 r,int m,float w){if(m==1&&r.y>2.6)w=mix(-.12,w,ss(.1,.5,slit(r)));if(m==2)w*=.9;if(m==4)w*=.5;return w;}`,
  paint: `
/// Кожа: оливковая, сверху темнее, пятна с тёмной кромкой, пузо и горло кремовые.
void hide(float cream){
 float m=noise(q*.55+3.),sp=noise(q*14.);
 vec3 g=mix(C(0x97963f),C(0x7a7d35),ss(.35,.75,m));g=mix(g,C(0x676b30),ss(9.,15.5,q.z-q.y*.55)*.7);g=mix(g,C(0xb3ab55),ss(.62,.8,noise(q*1.7+9.))*.45);
 vec3 y=mix(C(0xeedda9),C(0xdcc488),ss(.35,.8,m));
 c=mix(g,y,cream);
 float s=aux.x+.1*(n1-.5);
 c=mix(c,mix(C(0x43452a),C(0x5a5534),n2),cut(-s)*(1.-cream));
 ink=max(ink,line(s,.028)*(1.-cream)*step(.42,n1)*.8);
 c*=.9+.2*sp;c=mix(c,c*.72,ss(.72,.86,n2)*(1.-cream)*.8);
 // мокрый блик пятнами
 gloss=.34*ss(.3,.6,noise(q*1.3+5.))*(1.-.6*cream);ridge=1.3;fold=vec2(.13,.36);soft=.42;rimT=.03;
}
bool paint(){
 if(mat==0||mat==1){
  if(mat==0&&aux.y>1.2)ao=max(ao,.62); // бедро в покое внутри пуза: наружу выходит без его тени
  float a=around(q),z=atan(abs(q.x),q.y+.6),e=(noise(q*1.6)-.5)*.3;
  float belly=mat==1?0.:cut(1.12-.7*ss(6.,9.4,q.z)-z+e)*(1.-ss(.25,.5,aux.y+e*.6))*step(2.2,q.z+e);
  float m=mouth(min(a,1.42)),chin=mat==0?0.:cut(m-q.z)*cut(1.5-a+e*.2);
  hide(max(belly,chin));
  // крапины на пузе и подбородке
  float cream=max(belly,chin);
  vec3 k=q*vec3(1.05,1.05,1.15),i=floor(k),u=fract(k)-.5;float rnd_=hash(i+3.),dotd=length(u-(vec3(hash(i),hash(i+7.),hash(i+13.))-.5)*.4)-.1-.1*rnd_;
  c=mix(c,C(0x97924f),cut(-dotd)*step(.7,rnd_)*cream);
  if(mat==1){
   // рот: жирная черта, к углам толще, на концах завиток
   if(q.y>2.2&&q.z<12.6){float w=.085+.05*ss(.3,1.2,a);ink=max(ink,line(q.z-m,w)*step(a,${n3(LIPS.end)}+.05));
    vec2 en=vec2((a-${n3(LIPS.end)})*4.7,q.z-mouth(${n3(LIPS.end)}));ink=max(ink,1.-ss(.2,.26,length(en*vec2(1.,.8))));}
   // разрез глаза обведён чисто
   float s=slit(q),near=length(vec3(abs(q.x),q.yz)-EYE);
   if(q.y>2.6){ink=max(ink,1.-ss(.1,.16,s));c=mix(c,c*.6,(1.-ss(.1,.4,s))*.8);}
   rimK=ss(2.2,3.,near)*.8;
   if(near<2.6)gloss=0.;
   float nz=ss(.6,1.3,length((vec3(abs(q.x),q.yz)-vec3(.6,6.4,13.2))*vec3(1.,.8,.8)));ridge*=nz;gloss*=nz;
   // складки: под нижней губой и за углом рта
   float u=(q.z-m+1.42+.25*sin(a*9.))*step(q.y,9.);ink=max(ink,line(u,.075*ss(.25,.6,a)*ss(1.05,.8,a))*ss(.3,.5,a)*(1.-ss(1.,1.05,a))*step(.35,noise(q*1.1)));
  }
 }
 else if(mat==2){
  vec2 at=aux;aux.x=2.;hide(0.);aux=at; // бородавок тут нет: aux — место на кисти
  float pad=cut(aux.y-.66+.12*n1)*ss(.3,.6,aux.x);c=mix(c,C(0xd9c98c)*(.86+.2*n2),pad);
  c=mix(c,C(0xb3b160)*(.9+.2*n2),ss(3.2,3.9,aux.x)*.8*(1.-pad));
 }
 else if(mat==3){
  aux.x=2.;hide(0.);
  // пальцы светлее, перепонка темнее и с жилками
  vec2 u=vec2(abs(q.x)-${n3(ANKLE[0])},q.y+.5);float t=atan(u.x,u.y),r=length(u),g=fract((t+.62)/.4+.5)-.5;
  float web=ss(1.3,1.7,r)*(1.-ss(.42,.5,q.z))*ss(.14,.22,abs(g))*step(abs(t),.62)*step(r,2.95);c=mix(c,C(0x55612c),web*.8);
  c=mix(c,C(0xb9b566)*(.9+.2*n2),ss(3.1,3.5,r)*.8);c=mix(c,C(0xcdbf86),ss(.12,.04,q.z));
 }
 else if(mat==4){c=mix(C(0x2f6a2f),mix(C(0x5d9a35),C(0x93c44c),n2),ss(.4,.6,aux.x));gloss=.3;fold=vec2(9.,10.);}
 else if(mat==20){
  // глаз свой: жёлтый во весь разрез, зрачок лежит плашмя, веко тяжёлое
  float sx=sign(q.x);vec3 e=vec3(EYE.x*sx,EYE.yz),d=normalize(q-e),g=normalize(vec3(uGaze.x+sx*.16,1.,uGaze.y-.1));
  float ex=abs(q.x)-EYE.x,ez=q.z-EYE.z,top=.3+.46*ex,a=acos(clamp(dot(d,g),-1.,1.));
  vec3 rt=normalize(cross(g,vec3(0,0,1))),up=cross(rt,g);vec2 k=vec2(dot(d,rt),dot(d,up));
  c=mix(C(0xfff1cf),C(0xd9bf83),ss(top-.55,top-.25,ez));
  vec3 ir=mix(C(0xffd23a),C(0xd98a12),ss(-.3,.5,(-k.y)*1.3));ir*=.82+.34*noise(vec3(atan(k.y,k.x)*8.,2.,length(k)*3.));
  c=mix(c,ir,1.-cut(a-.6));c=mix(c,INK,line(a-.6,.055));
  float pu=length(max(abs(k)-vec2(.17,.0),0.))-.15;c=mix(c,INK,1.-cut(pu));c=mix(c,C(0xa35a10),line(pu-.05,.03)*.7);
  vec3 h1=normalize(g+vec3(.3,0.,.2));c=mix(c,vec3(1.),1.-cut(acos(clamp(dot(d,h1),-1.,1.))-.1));
  h1=normalize(g+vec3(-.28,0.,-.24));c=mix(c,vec3(1.,.92,.72),(1.-cut(acos(clamp(dot(d,h1),-1.,1.))-.055))*.8);
  float l=mix(top+.12,-1.1,uGaze.z);c=mix(c,C(0x82843a)*(.85+.3*n2),cut(ez-l));c=mix(c,INK,1.-ss(.1,.17,-slit(q)));c=mix(c,INK,line(ez-l,.08)*step(.02,uGaze.z));
  c*=mix(.72,1.,ss(.0,.5,ao));done=true;
 }
 else return false;
 return true;}`,
};

export default {
  key: 'zhaba', name: 'Зина', alt: 'Жаба Зина', rig, parts: PARTS, glsl,
  page: {
    mid: 7.6, face: 11.8, eye: [0, 0.7, 2.9],
    pace: { walk: { cycle: 0.92, reach: 2.8, stance: 0.5 }, run: { cycle: 0.6, reach: 4.4, stance: 0.36 }, sneak: { cycle: 1.35, reach: 2.6, stance: 0.62 } },
    /// Прыжок двумя ногами: доля `S` цикла на земле, размах `R`, высота `H`, наклон `L`.
    hop(ph, S, R, H, L) {
      ph -= floor(ph);
      const o = {};
      if (ph < S) {
        const u = ph / S, low = sin(PI * clamp(u * 1.25)) * step(1, 0.7, u), go = step(0.6, 1, u);
        Object.assign(o, {
          hz: -0.35 - 1.25 * low + 0.25 * go, hy: -0.5 * low + 0.3 * go, hp: mix(0.02 - L * 0.4 * low, -L, go), sp: -0.1 - 0.12 * low + 0.12 * go, gp: 0.05 * low - 0.06 * go, sq: 1 - 0.13 * low + 0.05 * go,
          ay: mix(mix(2.4, 0.6, step(0, 0.5, u)), -2.6, go), az: mix(-2.9 + 0.5 * low, -2.2, go), ax: 1.7, y: R / 2 - R * u, z: 0, a: -1.05 * go,
        });
      } else {
        const u = (ph - S) / (1 - S), arc = 4 * u * (1 - u), back = step(0.45, 0, u), land = step(0.6, 1, u);
        Object.assign(o, {
          up: H * arc, hz: -0.1 - 0.25 * land - 0.25 * sin(PI * u), hy: 0.3 * (1 - land), hp: mix(-L, 0.02, step(0.25, 1, u)), sp: 0.02 - 0.12 * land, gp: -0.06 * (1 - land), sq: 1.05 - 0.05 * land,
          ay: mix(-2.6, 2.4, step(0.1, 0.85, u)), az: mix(-2.2, -2.9, step(0.2, 1, u)) + 1.5 * sin(PI * u), ax: 1.7 + 1.5 * sin(PI * u), y: -R / 2 * back - 0.9 * sin(PI * clamp(u * 2.2)) + R / 2 * step(0.2, 1, u), z: 0.9 * sin(PI * u), a: mix(-1.05, 0.12, step(0.3, 0.95, u)),
        });
      }
      const { ax, ay, az, y, z, a, ...p } = o;
      for (const s of 'RL') Object.assign(p, { ['A' + s + 'x']: ax, ['A' + s + 'y']: ay, ['A' + s + 'z']: az, ['F' + s + 'x']: 2.6, ['F' + s + 'y']: y, ['F' + s + 'z']: z, ['F' + s + 'a']: a, ['F' + s + 'w']: 0.45, ['F' + s + 'k']: 1.1, ['p' + s + 'y']: -1, ['c' + s]: 0.55 });
      return pose(p);
    },
    moves: {
      walk(ph, a) { return a.rig.page.hop(ph, 0.5, 2.8, 1.5, 0.2); },
      run(ph, a) { return a.rig.page.hop(ph, 0.36, 4.4, 3.3, 0.42); },
    },
    tune(p, a) {
      const g = a.gun, q = { ...p, hp: p.hp * 0.75, sp: p.sp * 0.6, hz: max(p.hz, -1.75), gw: p.gw * 0.8 };
      for (const s of 'RL') { q['F' + s + 'k'] = max(p['F' + s + 'k'], 0.9); q['F' + s + 'w'] = max(p['F' + s + 'w'], 0.35); if (a.shot?.name === 'jump') q['A' + s + 'z'] += 1.1 * step(-0.9, -1.6, q.hz); } // на приземлении кулак не уходит в пол
      q.gx = mix(p.gx, 2.6, g); q.gy = p.gy + 0.6 * g; q.gz = p.gz + 0.3 * g;
      return q;
    },
    /// Его глазами: плечи широкие, поэтому лапы сведены ближе и дальше от лица.
    own(q, p) {
      for (const s of 'RL') { const palm = p['u' + s] > 0.5; q['A' + s + 'x'] -= palm ? 1.12 : 0.95; q['A' + s + 'y'] = min((palm ? q['A' + s + 'y'] : max(q['A' + s + 'y'], 3.5)) + 0.6, 5.7); q['A' + s + 'z'] -= 0.1; }
      return q;
    },
    /// Горло раздувается: в покое — медленно и сильно, на бегу — часто и чуть.
    drive(put, { Q, P, B, REST, d, actor }) {
      const s = sin(d.t * mix(2.1, 9, actor.move)), k = max(s, 0) ** 1.5 * mix(1, 0.3, actor.move);
      put(B.throat, Q[B.head], add(P[B.head], qrot(Q[B.head], add(sub(REST[B.throat], REST[B.head]), [0, k * 0.75, k * -0.4]))));
    },
  },
};
