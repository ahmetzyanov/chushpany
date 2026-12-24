// Ушанка: стёганая кожа в заломах, меховой козырёк со звездой, уши опущены и оторочены мехом, на концах завязки.
import { max, min, abs, hypot, sin, cos, exp, atan2, PI, melt, carve, egg, cone, box, tuft, tufts, mix, sub, norm, step, clamp, side, only, headgear } from '../kit.mjs';

/// Свой на каждый клок разброс, от -1 до 1.
const wild = (i, k = 1) => sin(i * 12.9898 * k + k * 4.1);
/// `n` точек поровну вдоль замкнутой кривой f(0..1): [место, наружу] в её плоскости.
const walk = (f, n) => {
  const p = Array.from({ length: 601 }, (_, i) => f(i / 600)), l = [0];
  for (let i = 1; i <= 600; i++) l.push(l[i - 1] + hypot(p[i][0] - p[i - 1][0], p[i][1] - p[i - 1][1]));
  return Array.from({ length: n }, (_, k) => { const i = clamp(l.findIndex((c) => c >= (k + 0.5) / n * l[600]), 1, 599), t = [p[i + 1][0] - p[i - 1][0], p[i + 1][1] - p[i - 1][1]], m = hypot(...t); return [p[i], [t[1] / m, -t[0] / m]]; });
};

// ---------------------------------------------------------------- ухо: язык, свисает от виска. e — до края, w — наружу от головы

const EAR = { top: [-0.15, 0.3], low: [-0.55, -2.35], r: [1.95, 1.6] };
const earX = (y, z) => 4.5 + 0.75 * step(0, -3.5, z) - 0.05 * (y + 0.3) ** 2;
const earEdge = (y, z) => cone(0, y, z, [0, ...EAR.top], [0, ...EAR.low], ...EAR.r);

/// Кожа одним куском: колпак в три полотнища перетекает в уши.
const leather = (x, y, z) => {
  x = abs(x);
  const a = atan2(x, -y), seam = x - 1.5 - 0.12 * y, big = step(0.2, 1.6, z);
  let d = egg(x, y, z, 0, -0.1, 1.35, 4.5, 4.7, 3.35) - 0.3 * (1 - exp(-abs(seam) * 2)) * big;
  // заломы: полотнища осели под своим весом, складки рвутся на швах
  const fold = (at, w, k) => k * exp(-(abs((z - at) / w) ** 1.6)), free = step(0.05, 0.5, abs(seam)), out = step(0, 0.3, seam);
  d += free * (fold(1.25 + 0.42 * sin(a * 1.9 + 0.3) - 0.5 * (1 - out), 0.2, 0.34) + fold(2.45 + 0.5 * sin(a * 1.5 + 2.6), 0.18, 0.28 * out * step(0.3, 0.9, a)) + fold(3.35 - 0.3 * a, 0.16, 0.16 * out * step(1.9, 1.2, a)));
  // внутри сплошная: макушка примята под свод, полость никто не увидит
  d = carve(d, max(hypot(x, y) - 3.95, z - 0.5), 0.1);
  const e = earEdge(y, z), w = x - earX(y, z);
  const puff = 0.3 + 0.16 * step(0, -1, e) - 0.17 * exp(-(((z + 1.0 - 0.35 * y) / 0.17) ** 2)) - 0.1 * exp(-(((z + 2.2 + 0.25 * y) / 0.15) ** 2)) * step(-0.9, 0.6, y);
  const flap = max(hypot(max(e + 0.8, 0), max(abs(w - 0.12) - puff, 0)) - 0.14, z - 1.0);
  return melt(d, flap, 0.5);
};

// ---------------------------------------------------------------- мех

const EDGE = walk((t) => { const s = t * 2 * PI, h = (sin(s) + 1) / 2, r = mix(EAR.r[1], EAR.r[0], h); return [mix(EAR.low[0], EAR.top[0], h) + r * cos(s), mix(EAR.low[1], EAR.top[1], h) + r * sin(s)]; }, 34).filter(([p]) => p[1] < 0.75);
const TRIM = EDGE.flatMap(([[y, z], [oy, oz]], i) => {
  const at = (k, w, s) => [earX(y, z) + w, y + oy * k - oz * s, z + oz * k + oy * s - max(k, 0) * 0.35], j = wild(i) * 0.22;
  return [tuft(at(-0.55, 0.15, 0), at(0.05, 0.3, j * 0.5), at(0.42 + 0.14 * wild(i, 3), 0.22, j), 0.36), tuft(at(-0.5, -0.2, 0.25), at(0.0, -0.2, 0.25), at(0.36, -0.15, 0.25 + j), 0.34)];
});
/// Опушка сзади — от уха до уха.
const NAPE = Array.from({ length: 23 }, (_, i) => {
  const a = PI + (i - 11) / 11 * 1.12, at = (r, z, s = 0) => [r * sin(a + s), r * cos(a + s), z], j = wild(i, 2) * 0.05;
  return tuft(at(4.5, 0.3), at(4.9, -0.35, j / 2), at(4.85, -1.05 - 0.22 * wild(i, 5), j), 0.44);
});
const trim = (x, y, z) => {
  x = abs(x);
  const e = earEdge(y, z), w = x - earX(y, z), a = abs(atan2(x, -y)), r = hypot(x, y);
  let d = melt(hypot(e + 0.32, w - 0.02) - 0.42, hypot(max(e + 0.3, 0), w + 0.2) - 0.24, 0.2);
  d = max(d, z - 0.75);
  d = melt(d, max(hypot(r - 4.5, max(abs(z + 0.1) - 0.35, 0)) - 0.38, (a - 1.2) * 4), 0.2);
  return tufts(x, y, z, x < 3.2 ? NAPE : [...NAPE, ...TRIM], d, 0.12);
};

/// Козырёк: меховая подушка, обнимает лоб. Развёртка: u — вокруг головы, z, w — от середины наружу.
const RV = 4.9, HALF = [4.55, 1.62], MID = 1.86;
const lean = (z) => 4.95 - 0.16 * (z - 0.3);
const visorAt = (u, z, w) => { const r = lean(z) + w, a = u / RV; return [r * sin(a), r * cos(a), z]; };
const flat = (x, y, z) => [atan2(x, y) * RV, z - MID, hypot(x, y) - lean(z)];
const visorEdge = (u, z) => { const a = abs(u) - HALF[0] + 1.05, b = abs(z) - HALF[1] + 1.05; return hypot(max(a, 0), max(b, 0)) + min(max(a, b), 0) - 1.05; };
const VISOR = walk((t) => { const s = -t * 2 * PI, k = (c, h) => h * Math.sign(c) * abs(c) ** 0.42; return [k(cos(s), HALF[0]), k(sin(s), HALF[1])]; }, 46).flatMap(([[u, z], [ou, oz]], i) => {
  ou = -ou; oz = -oz;
  const at = (k, w, s) => visorAt(u + ou * k - oz * s, MID + z + oz * k + ou * s - max(k + 0.3, 0) * 0.16, w), j = wild(i) * 0.26;
  return [tuft(at(-0.6, 0.12, 0), at(-0.05, 0.3, j * 0.4), at(0.4 + 0.13 * wild(i, 3), 0.18, j), 0.37), tuft(at(-1.0, 0.42, 0.22), at(-0.5, 0.62, 0.22 + j * 0.3), at(-0.02 + 0.12 * wild(i, 7), 0.5, 0.22 + j), 0.3), tuft(at(-0.6, -0.3, 0.2), at(-0.1, -0.25, 0.2), at(0.3, -0.25, 0.2 - j), 0.36)];
});
const visor = (x, y, z) => {
  if (y < 0.5) return max(0.6, 1.5 - y);
  const [u, v, w] = flat(x, y, z), e = visorEdge(u, v);
  const d = hypot(max(e + 0.62, 0), max(abs(w) - 0.1, 0)) - 0.56;
  return tufts(x, y, z, VISOR, d, 0.12);
};

// ---------------------------------------------------------------- мелочи

/// Звезда гранями.
const star = (x, y, z) => {
  const [u, v, w] = flat(x, y, z), k = [0.809017, -0.587785], R = 1.12;
  let p = [abs(u), v - 0.02];
  for (const m of [1, -1]) { const h = 2 * max(m * k[0] * p[0] + k[1] * p[1], 0); p = [p[0] - h * m * k[0], p[1] - h * k[1]]; }
  p = [abs(p[0]), p[1] - R];
  const b = [-0.46 * k[1], 0.46 * k[0] - 1], h = clamp((p[0] * b[0] + p[1] * b[1]) / (b[0] * b[0] + b[1] * b[1]), 0, R), d = hypot(p[0] - b[0] * h, p[1] - b[1] * h) * Math.sign(p[1] * b[0] - p[0] * b[1]);
  return max(d, abs(w - 0.62) - 0.12 - 0.42 * max(-d, 0)) - 0.02;
};
const tie = (x, y, z) => {
  const t = clamp((-3.5 - z) / 1.7), at = earX(EAR.low[0], -3.6) + 0.12 * t;
  return box(x - at, y - EAR.low[0] - 0.12 * sin(t * 4), z + 4.35, 0.13, 0.3 + 0.05 * t, 0.85, 0.09);
};

const swayed = (p) => { const k = step(0.5, -1.4, p[2]) * step(-2.7, -1.9, p[1]); return [['hat', 1 - k], ['flap' + side(p), k]]; };
/// Куда лежит мех: на козырьке от звезды к краям, на ушах и сзади — прочь от кожи и вниз.
const fluff = (p) => { const [u, v] = flat(...p), l = hypot(u * 0.6, v) || 1; return norm(sub(visorAt(u + u * 0.12 / l, p[2] + v * 0.2 / l - 0.07, 0), visorAt(u, p[2], 0))); };
const trimFlow = (p) => {
  const [y, z] = [p[1], p[2]], g = (dy, dz) => earEdge(y + dy, z + dz) - earEdge(y - dy, z - dz);
  return abs(p[0]) > 3.2 && y > -2.4 ? norm([0, g(0.05, 0), g(0, 0.05) - 0.03]) : [0, 0, z > 0.1 ? 1 : -1];
};

export default {
  key: 'ush', name: 'Ушанка',
  rig: headgear([{ name: 'flapR', at: [4.4, -0.2, 0.2] }]),
  parts: [
    { name: 'кожа', mat: 0, sdf: leather, lo: [-6.2, -5.4, -4], hi: [6.2, 5.2, 5.4], cell: 0.29, bones: swayed, aux: (p) => [p[2] < 0.6 && abs(p[0]) > 3.4 ? earEdge(p[1], p[2]) : 1, 0] },
    { name: 'опушка', mat: 1, sdf: trim, lo: [-6.4, -5.6, -4.9], hi: [6.4, 2.7, 1.4], cell: 0.235, bones: swayed, flow: trimFlow },
    { name: 'козырёк', mat: 1, sdf: visor, lo: [-5.6, 0.6, -0.5], hi: [5.6, 6.2, 4.2], cell: 0.21, bones: only('hat'), flow: fluff, aux: (p) => { const [u, v] = flat(...p); return [visorEdge(u, v), 1]; } },
    { name: 'звезда', mat: 2, sdf: star, lo: [-1.4, 4.6, 0.5], hi: [1.4, 6.2, 3.2], cell: 0.14, bones: only('hat') },
    { name: 'завязки', mat: 3, sdf: tie, lo: [4.6, -1.3, -5.4], hi: [6, 0.2, -3.3], cell: 0.16, bones: only('flapR'), twin: true },
  ],
  glsl: {
    common: '', furry: [1], pen: 'float pen(vec3 r,int m,float w){return m==2?w*.7:w;}',
    paint: `
bool paint(){
 if(mat==0){ // кожа: потёртая по выпуклому, швы прострочены
  float x=abs(q.x),seam=x-1.5-.12*q.y,a=atan(x,-q.y);
  float rub=noise(vec3(a*1.6,q.z*4.6,q.y*.7)+.6*n1);
  c=mix(C(0x6a371d),C(0x8a4c2b),ss(.25,.7,rub));c=mix(c,C(0xb8784a),ss(.66,.76,rub)*ss(-.02,.06,dent)*.6);
  if(q.z>.9){ink=max(ink,line(seam,.055));c=mix(c,C(0xd9a672),line(abs(seam)-.2,.035)*step(.42,fract(a*5.+q.z*2.)));}
  c=mix(c,C(0xd9a672),line(aux.x+.98,.035)*step(q.z,0.)*step(.42,fract(q.z*2.3+q.y*1.2)));
  fold=vec2(.05,.2);ridge=1.9;gloss=.22*ss(.5,.62,rub);soft=.6;rimT=.05;
  if(dot(q.xy,q.xy)<15.9&&q.z<.6)c=C(0x2a1a12);
 }else if(mat==1){ // мех: к краю светлее
  coat(8.,3.6);
  c=mix(C(0xf3e6c8),C(0xcfae7c),ss(-.35,-1.5,aux.x+(h-.5)*.9)*.75*aux.y);
  strands();fold=vec2(.16,.42);foldH=.1;rimT=.1;
 }else if(mat==2){c=C(0xd23b26)*(.88+.2*n1);gloss=.5;fold=vec2(.5,.9);}
 else if(mat==3){c=C(0x7b4425)*(.8+.35*n1);ink=max(ink,line(abs(q.y+.55-.12*sin(clamp((-3.5-q.z)/1.7,0.,1.)*4.))-.2,.018)*.7);}
 else return false;
 return true;}
`,
  },
  page: {
    sit: { up: 0.15, room: [3.75, 3.1, 2.6, 0] },
    /// Уши хлопают: на бегу полощутся, в прыжке взлетают.
    swing(name, d, a) {
      const m = name === 'flapR' ? -1 : 1, run = clamp(a.speed / 40, 0, 1.2), beat = sin(a.t * (3 + 13 * run) + (m > 0 ? 0.7 : 0)) * (0.015 + 0.1 * run);
      return [-0.3 * run + d[0] * 0.25, m * max(0.05 + 0.18 * run + beat + max(-d[0], 0) * (a.rig.key === 'mol' ? 0.2 : 0.9) + ({ enot: 0.36, lisa: 0.34, blokha: 0.3, krot: 0.2 }[a.rig.key] ?? 0) + m * d[1] * 0.35, -0.04)];
    },
  },
};
